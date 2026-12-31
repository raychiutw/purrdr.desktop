use std::future::{pending, poll_fn, ready};
use std::mem::replace;
use std::pin::{Pin, pin};
use std::sync::{Arc, Weak};
use std::task::{Context, Poll};
use std::time::Duration;

use purrdr_relay_client::{
    Chat, Connection, ConnectionStatus, Conversation, ConversationChange, ConversationId,
    Credentials, Error, NewDeviceChange, OtherChatUpdates, OtherChats, RequestChange,
    SshDestination, SshJoin, SuggestionChange, Suggestions, TodoUpdates, Todos, Workspace,
    WorkspaceUpdates,
};
use tokio::sync::mpsc::{UnboundedReceiver, WeakSender};
use tokio::sync::oneshot;
use tokio::time::{Instant, sleep, sleep_until};

use crate::adding::is_another_host;
use crate::cause::{Cause, HerdrTrouble, LineTrouble};
use crate::connections::SignInKey;
use crate::conversation::Change;
use crate::editing::{Sameness, has_moved};
use crate::relay_access::PairingMark;
use crate::requests::Abilities;
use crate::secrets::Asking;
use crate::services::{Event, Reach, Reporter};
use crate::{
    ConnectionKind, ConnectionMethod, HostId, HostServiceId, HostTrouble, SshTrouble, Viewer,
};

const FIRST_RETRY: Duration = Duration::from_secs(5);
const LONGEST_RETRY: Duration = Duration::from_secs(60);
const PATIENCE: Duration = Duration::from_secs(15);

pub(crate) enum News {
    SignedOut(SignedOut),
    CredentialsRead,
    Reached {
        connection: Weak<Connection>,
        greeting: Greeting,
        service: Option<HostServiceId>,
        pairing: Option<PairingMark>,
    },
    GreetedAgain(Greeting, bool),
    Standing(Standing),
    Ended(HostTrouble),
    TakesLong,
    Chats(Vec<Chat>),
    OtherChats(OtherChats),
    HostTooOldForSources,
    LastMessagesRead,
    Workspaces(Result<Vec<Workspace>, Cause>),
    ListedAgain(Result<(), Cause>),
    Conversation(ToFollow, Result<Change, Cause>),
    Suggestion(ToFollow, Option<String>),
    Todos(ToFollow, Todos),
    Request(RequestChange),
    NewDevices(NewDeviceChange),
}

#[derive(Clone, Copy)]
pub(crate) struct Greeting {
    pub read_only: bool,
    pub abilities: Abilities,
}

impl Greeting {
    fn of(connection: &Connection) -> Self {
        Self {
            read_only: connection.is_read_only(),
            abilities: Abilities::of(connection),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SignedOut {
    Missing,
    Unreadable,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Standing {
    Ready,
    Listing,
    Lost(Option<HostTrouble>),
    Refused(HostTrouble),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Reader {
    Chat(Viewer),
    Page(Viewer),
}

pub(crate) type ToFollow = (Reader, ConversationId);

pub(crate) enum ToRead {
    ListAgain,
    Read(Vec<ToFollow>),
    ReadAgain(Reader),
    Older(Reader),
    WorkspacesAgain,
    LastMessages,
}

pub(crate) struct ToWatch {
    pub key: SignInKey,
    pub method: ConnectionMethod,
    pub service: Option<HostServiceId>,
    pub generation: u64,
    pub after: Duration,
    pub asking: Asking,
    pub reading: Vec<ToFollow>,
    pub asked: UnboundedReceiver<ToRead>,
}

#[derive(Clone)]
pub(crate) struct Finishing(pub WeakSender<()>);

#[derive(Clone)]
pub(crate) struct WayIn {
    pub reach: Reach,
    pub key: SignInKey,
    pub method: ConnectionMethod,
    pub service: Option<HostServiceId>,
    pub finishing: Finishing,
    pub reporter: Reporter,
}

struct Teller {
    host: HostId,
    generation: u64,
    reporter: Reporter,
}

impl Teller {
    fn tell(&self, news: News) {
        let (host, now) = (self.host.clone(), Instant::now());
        self.reporter
            .report(Event::Watched(host, self.generation, now, news));
    }

    async fn while_waiting<T>(&self, tells_at: &mut Instant, work: impl Future<Output = T>) -> T {
        let mut work = pin!(work);
        loop {
            tokio::select! {
                biased;
                done = &mut work => return done,
                () = sleep_until(*tells_at) => {
                    self.tell(News::TakesLong);
                    *tells_at += PATIENCE;
                }
            }
        }
    }
}

impl Reach {
    pub async fn watch(self, to_watch: ToWatch, finishing: Finishing, reporter: Reporter) {
        let ToWatch {
            key,
            method,
            service,
            generation,
            after,
            asking,
            reading: wanted,
            asked,
        } = to_watch;
        let teller = Teller {
            host: key.host.clone(),
            generation,
            reporter,
        };
        sleep(after).await;
        let Some(mut credentials) = self.wait_for_credentials(&key, asking, &teller).await else {
            return teller.tell(News::SignedOut(SignedOut::Missing));
        };
        if method.kind != ConnectionKind::Ssh && has_moved(&method, &credentials) {
            return teller.tell(News::SignedOut(SignedOut::Missing));
        }
        let way = WayIn {
            reach: self,
            key,
            method,
            service,
            finishing,
            reporter: teller.reporter.clone(),
        };
        let mut desk = Desk {
            asked,
            wanted,
            suggested: Vec::new(),
        };
        let mut tells_at = Instant::now() + PATIENCE;
        let mut wait = FIRST_RETRY;
        loop {
            let connecting = way.connect(&mut credentials);
            let trouble = match teller.while_waiting(&mut tells_at, connecting).await {
                Ok(connection) => {
                    wait = FIRST_RETRY;
                    let connection = Arc::new(connection);
                    let meter = connection.traffic_meter();
                    let metered = Event::Metered(teller.host.clone(), meter);
                    teller.reporter.report(metered);
                    teller.tell(News::Reached {
                        connection: Arc::downgrade(&connection),
                        greeting: Greeting::of(&connection),
                        service: connection.host_id().map(HostServiceId::new),
                        pairing: PairingMark::of(&credentials),
                    });
                    let ended = follow(&connection, &mut desk, &teller).await;
                    desk.withdraw(&teller, |_| true);
                    tells_at = Instant::now() + PATIENCE;
                    ended
                }
                Err(trouble) => trouble,
            };
            teller.tell(News::Ended(trouble));
            if !trouble.may_pass() {
                return;
            }
            teller.while_waiting(&mut tells_at, sleep(wait)).await;
            wait = (wait * 2).min(LONGEST_RETRY);
        }
    }

    async fn wait_for_credentials(
        &self,
        key: &SignInKey,
        asking: Asking,
        teller: &Teller,
    ) -> Option<Credentials> {
        let mut wait = FIRST_RETRY;
        let mut credentials = self.load(key, asking).await;
        while credentials.is_err() {
            teller.tell(News::SignedOut(SignedOut::Unreadable));
            sleep(wait).await;
            wait = (wait * 2).min(LONGEST_RETRY);
            credentials = self.load(key, Asking::Never).await;
            if matches!(credentials, Ok(Some(_))) {
                teller.tell(News::CredentialsRead);
            }
        }
        credentials.ok().flatten()
    }
}

impl WayIn {
    pub async fn connect(&self, credentials: &mut Credentials) -> Result<Connection, HostTrouble> {
        self.catch_up(credentials).await;
        if let Some(destination) = self.moves_to(credentials) {
            match self.move_there(destination, credentials.clone()).await {
                Ok(new) => *credentials = new,
                Err(trouble) => {
                    self.catch_up(credentials).await;
                    if has_moved(&self.method, credentials) {
                        return Err(trouble);
                    }
                }
            }
        }
        let connected = self.reach.client.connect(credentials).await;
        connected.map_err(|error| Cause::from(error).into())
    }

    async fn catch_up(&self, credentials: &mut Credentials) {
        if has_moved(&self.method, credentials)
            && let Ok(Some(kept)) = self.reach.load(&self.key, Asking::Never).await
        {
            *credentials = kept;
        }
    }

    fn moves_to(&self, credentials: &Credentials) -> Option<SshDestination> {
        let destination = self.method.ssh_destination();
        destination.filter(|_| has_moved(&self.method, credentials))
    }

    async fn move_there(
        &self,
        destination: SshDestination,
        old: Credentials,
    ) -> Result<Credentials, HostTrouble> {
        let Some(under_way) = self.finishing.0.upgrade() else {
            return Err(HostTrouble::Unknown);
        };
        let way = self.clone();
        let (tell, moved) = oneshot::channel();
        tokio::spawn(async move {
            let left = old.ssh_destination().cloned();
            let places = left.into_iter().chain([destination.clone()]);
            let signing_in = way.reach.host_keys.signs_in_at(places);
            way.sign_in_there(&destination, old, tell).await;
            drop(signing_in);
            way.reach.forget_host_keys(&way.reporter).await;
            drop(under_way);
        });
        moved.await.unwrap_or(Err(HostTrouble::Unknown))
    }

    async fn sign_in_there(
        &self,
        destination: &SshDestination,
        old: Credentials,
        tell: oneshot::Sender<Result<Credentials, HostTrouble>>,
    ) {
        let new = match self.join_there(destination).await {
            Ok(new) => new,
            Err(trouble) => {
                let _ = tell.send(Err(trouble));
                return;
            }
        };
        let moved = self.take_place(&old, &new).await;
        let left_over = match moved {
            Ok(()) => {
                let left = old.ssh_destination().cloned();
                self.reach.host_keys.leaves(&self.key, left);
                old
            }
            Err(_) => new.clone(),
        };
        let _ = tell.send(moved.map(|()| new));
        if self.reach.revoke(&left_over, Some(&self.key.host)).await {
            let host = self.key.host.clone();
            self.reporter.report(Event::LeftBehind(host));
        }
    }

    async fn join_there(&self, destination: &SshDestination) -> Result<Credentials, HostTrouble> {
        let failed = |error: Error| HostTrouble::from(Cause::from(error));
        let (client, device_name) = (&self.reach.client, &self.reach.device_name);
        let joined = client.join_ssh(destination, device_name).await;
        match joined.map_err(failed)? {
            SshJoin::Joined(credentials) => Ok(credentials),
            SshJoin::ConfirmHostKey(_) => Err(SshTrouble::HostKeyUnknown.into()),
        }
    }

    async fn take_place(&self, old: &Credentials, new: &Credentials) -> Result<(), HostTrouble> {
        let answered = self.reach.who_answers(new).await?;
        let known = (Some(old), self.service.as_ref());
        match Sameness::of(known, (new, answered.as_ref())) {
            Sameness::Same => {}
            Sameness::Another | Sameness::Unknown => return Err(HostTrouble::IdentityChanged),
        }
        let _turn = self.reach.turn(&self.key).await;
        let kept = self.reach.load(&self.key, Asking::Never).await;
        let is_kept =
            matches!(kept, Ok(Some(kept)) if kept.to_secret_string() == old.to_secret_string());
        if !is_kept {
            return Err(HostTrouble::Unknown);
        }
        if self.reach.save(&self.key, new).await.is_err() {
            self.reach.put_back(&self.key, Some(old)).await;
            return Err(HostTrouble::Unknown);
        }
        Ok(())
    }
}

impl From<SshTrouble> for HostTrouble {
    fn from(trouble: SshTrouble) -> Self {
        Self::Ssh(trouble)
    }
}

struct Desk {
    asked: UnboundedReceiver<ToRead>,
    wanted: Vec<ToFollow>,
    suggested: Vec<ToFollow>,
}

impl Desk {
    fn hears_suggestion(&mut self, teller: &Teller, followed: ToFollow, text: Option<String>) {
        if text.is_none() {
            return self.withdraw(teller, |suggested| *suggested == followed);
        }
        if !self.suggested.contains(&followed) {
            self.suggested.push(followed.clone());
        }
        teller.tell(News::Suggestion(followed, text));
    }

    fn withdraw(&mut self, teller: &Teller, is_it: impl Fn(&ToFollow) -> bool) {
        for followed in self.suggested.extract_if(.., |followed| is_it(followed)) {
            teller.tell(News::Suggestion(followed, None));
        }
    }
}

type Suggesting = Pin<Box<dyn Future<Output = (Suggestions, Option<SuggestionChange>)> + Send>>;

fn listen(mut suggestions: Suggestions) -> Suggesting {
    Box::pin(async move {
        let change = suggestions.next().await;
        (suggestions, change)
    })
}

type NextTodos = Pin<Box<dyn Future<Output = Option<(TodoUpdates, Todos)>> + Send>>;

struct Reading {
    followed: ToFollow,
    conversation: Conversation,
    suggesting: Option<Suggesting>,
    todos: Option<NextTodos>,
    is_again: bool,
    is_refused: bool,
}

struct Read {
    followed: ToFollow,
    news: ReadNews,
}

enum ReadNews {
    Changed(Result<ConversationChange, Cause>, bool),
    Suggested(Option<String>),
    Todos(Todos),
    Over,
}

fn next_todos(mut updates: TodoUpdates) -> NextTodos {
    Box::pin(async move {
        let todos = updates.next().await?;
        Some((updates, todos))
    })
}

impl Reading {
    fn start(connection: &Connection, followed: &ToFollow) -> Self {
        let conversation = connection.conversation(&followed.1);
        let is_of_chat = matches!(followed.0, Reader::Chat(_));
        Self {
            followed: followed.clone(),
            suggesting: is_of_chat.then(|| listen(conversation.suggestions())),
            todos: is_of_chat.then(|| next_todos(conversation.todos())),
            conversation,
            is_again: false,
            is_refused: false,
        }
    }

    fn again(self) -> Self {
        Self {
            is_again: true,
            ..self
        }
    }

    fn poll(&mut self, cx: &mut Context<'_>) -> Poll<ReadNews> {
        if let Poll::Ready(change) = pin!(self.conversation.next()).poll(cx) {
            self.is_refused = matches!(change, Some(Err(Error::HostTooOld)));
            let was_again = replace(&mut self.is_again, false);
            return Poll::Ready(match change {
                Some(change) => ReadNews::Changed(change.map_err(Cause::from), was_again),
                None => ReadNews::Over,
            });
        }
        if let Some(suggesting) = &mut self.suggesting
            && let Poll::Ready((suggestions, change)) = suggesting.as_mut().poll(cx)
        {
            self.suggesting = change.is_some().then(|| listen(suggestions));
            return Poll::Ready(ReadNews::Suggested(match change {
                Some(SuggestionChange::Suggested(text)) => Some(text),
                Some(SuggestionChange::Withdrawn) | None => None,
            }));
        }
        let Some(next) = &mut self.todos else {
            return Poll::Pending;
        };
        let Poll::Ready(listed) = next.as_mut().poll(cx) else {
            return Poll::Pending;
        };
        self.todos = None;
        let Some((updates, todos)) = listed else {
            return Poll::Pending;
        };
        self.todos = Some(next_todos(updates));
        Poll::Ready(ReadNews::Todos(todos))
    }
}

async fn next(readings: &mut [Reading]) -> Read {
    poll_fn(|cx| {
        for reading in &mut *readings {
            if let Poll::Ready(news) = reading.poll(cx) {
                let followed = reading.followed.clone();
                return Poll::Ready(Read { followed, news });
            }
        }
        Poll::Pending
    })
    .await
}

async fn next_workspaces(
    workspaces: &mut Option<WorkspaceUpdates>,
) -> Option<Result<Vec<Workspace>, Cause>> {
    match workspaces {
        Some(updates) => Some(updates.next().await?.map_err(Cause::from)),
        None => pending().await,
    }
}

async fn next_others(others: &mut Option<OtherChatUpdates>) -> Option<Result<OtherChats, Error>> {
    match others {
        Some(updates) => updates.next().await,
        None => pending().await,
    }
}

async fn tell_others_in_hand(others: &mut Option<OtherChatUpdates>, teller: &Teller) {
    loop {
        tokio::select! {
            biased;
            update = next_others(others) => match update {
                Some(Ok(update)) => teller.tell(News::OtherChats(update)),
                _ => return,
            },
            () = ready(()) => return,
        }
    }
}

fn read_last_messages(others: Option<&OtherChatUpdates>) -> Refresh {
    let refresher = others.map(OtherChatUpdates::refresher);
    Box::pin(async move {
        let Some(refresher) = refresher else {
            return Ok(());
        };
        let result = refresher.refresh().await;
        if result.is_err() {
            sleep(PATIENCE).await;
        }
        result
    })
}

type Refresh = Pin<Box<dyn Future<Output = Result<(), Error>> + Send>>;

async fn refreshed(refresh: &mut Option<Refresh>) -> Result<(), Cause> {
    let Some(under_way) = refresh else {
        return pending().await;
    };
    let result = under_way.await;
    *refresh = None;
    result.map_err(Cause::from)
}

async fn follow(connection: &Connection, desk: &mut Desk, teller: &Teller) -> HostTrouble {
    while let Ok(asked) = desk.asked.try_recv() {
        if let ToRead::Read(wanted) = asked {
            desk.wanted = wanted;
        }
    }
    let start = |followed: &ToFollow| Reading::start(connection, followed);
    let mut readings: Vec<_> = desk.wanted.iter().map(start).collect();
    let service = connection.host_id().map(HostServiceId::new);
    let mut statuses = connection.status();
    let mut chats = connection.watch_chats();
    let mut requests = connection.requests();
    let mut workspaces = Some(connection.watch_workspaces());
    let mut others = Some(connection.watch_other_chats());
    let mut asks = true;
    let mut new_devices = connection.new_devices();
    let mut hears_new_devices = true;
    let mut lost = None;
    let mut unlisted = None;
    let mut listed = false;
    let mut listing = true;
    let mut refresh: Option<Refresh> = None;
    let mut last_messages: Option<Refresh> = None;
    let mut told = None;
    let mut tells_at = None;
    loop {
        tokio::select! {
            () = passed(tells_at) => {
                teller.tell(News::TakesLong);
                tells_at = Some(Instant::now() + PATIENCE);
            }
            status = statuses.next() => match status {
                Some(ConnectionStatus::Connected) => {
                    let answered = connection.host_id().map(HostServiceId::new);
                    if is_another_host(service.as_ref(), answered.as_ref()) {
                        return HostTrouble::IdentityChanged;
                    }
                    let was_lost = lost.take().is_some();
                    teller.tell(News::GreetedAgain(Greeting::of(connection), was_lost));
                    if was_lost {
                        chats = connection.watch_chats();
                        listing = true;
                        listed = false;
                        others = Some(connection.watch_other_chats());
                        last_messages = None;
                        if refresh.is_some() {
                            let refresher = chats.refresher();
                            refresh = Some(Box::pin(async move { refresher.refresh().await }));
                        }
                    }
                    tells_at = None;
                    if was_lost || !asks {
                        requests = connection.requests();
                        asks = true;
                    }
                    if !hears_new_devices {
                        new_devices = connection.new_devices();
                        hears_new_devices = true;
                    }
                    workspaces.get_or_insert_with(|| connection.watch_workspaces());
                    others.get_or_insert_with(|| connection.watch_other_chats());
                    let refused = readings.iter_mut().filter(|reading| reading.is_refused);
                    for reading in refused {
                        desk.withdraw(teller, |suggested| *suggested == reading.followed);
                        *reading = Reading::start(connection, &reading.followed);
                    }
                }
                Some(ConnectionStatus::Reconnecting(error)) => {
                    lost = Some(Cause::from(error));
                    tells_at = tells_at.or_else(|| Some(Instant::now() + PATIENCE));
                }
                Some(ConnectionStatus::Ended(error)) => return Cause::from(error).into(),
                None => return Cause::Line(LineTrouble::Lost).into(),
            },
            update = chats.next(), if listing && lost.is_none() => match update.map(|update| update.map_err(Cause::from)) {
                Some(Ok(update)) => {
                    listed = true;
                    unlisted = None;
                    teller.tell(News::Chats(update));
                }
                Some(Err(Cause::Line(_))) => {}
                Some(Err(cause)) => unlisted = Some(cause),
                None => listing = false,
            },
            result = refreshed(&mut refresh) => teller.tell(News::ListedAgain(result)),
            update = next_workspaces(&mut workspaces) => {
                if matches!(update, None | Some(Err(Cause::HostTooOld))) {
                    workspaces = None;
                }
                if let Some(update) = update {
                    teller.tell(News::Workspaces(update));
                }
            }
            update = next_others(&mut others), if lost.is_none() => match update {
                Some(Ok(update)) => teller.tell(News::OtherChats(update)),
                Some(Err(Error::HostTooOld)) => {
                    others = None;
                    teller.tell(News::HostTooOldForSources);
                }
                None => others = None,
                Some(Err(_)) => {}
            },
            _ = refreshed(&mut last_messages), if lost.is_none() => {
                tell_others_in_hand(&mut others, teller).await;
                teller.tell(News::LastMessagesRead);
            }
            change = requests.next(), if asks => match change {
                Some(Ok(change)) => teller.tell(News::Request(change)),
                Some(Err(error)) => asks = may_ask_again(error.into()),
                None => asks = false,
            },
            change = new_devices.next(), if hears_new_devices => match change {
                Some(Ok(change)) => teller.tell(News::NewDevices(change)),
                Some(Err(error)) => hears_new_devices = may_ask_again(error.into()),
                None => hears_new_devices = false,
            },
            Some(asked) = desk.asked.recv() => match asked {
                ToRead::ListAgain => {
                    let refresher = chats.refresher();
                    refresh = Some(Box::pin(async move { refresher.refresh().await }));
                    workspaces = Some(connection.watch_workspaces());
                    others = Some(connection.watch_other_chats());
                    if last_messages.is_some() {
                        last_messages = Some(read_last_messages(others.as_ref()));
                    }
                }
                ToRead::LastMessages => {
                    last_messages = Some(read_last_messages(others.as_ref()));
                }
                ToRead::Read(wanted) => {
                    readings.retain(|reading| wanted.contains(&reading.followed));
                    let is_new = |followed: &&ToFollow| !desk.wanted.contains(followed);
                    readings.extend(wanted.iter().filter(is_new).map(start));
                    desk.suggested.retain(|suggested| wanted.contains(suggested));
                    desk.wanted = wanted;
                }
                ToRead::WorkspacesAgain => workspaces = Some(connection.watch_workspaces()),
                ToRead::ReadAgain(reader) => {
                    let is_it = |followed: &&ToFollow| followed.0 == reader;
                    readings.retain(|reading| reading.followed.0 != reader);
                    desk.withdraw(teller, |suggested| suggested.0 == reader);
                    let again = desk.wanted.iter().filter(is_it).map(start);
                    readings.extend(again.map(Reading::again));
                }
                ToRead::Older(reader) => {
                    let mut readings = readings.iter();
                    if let Some(reading) = readings.find(|it| it.followed.0 == reader) {
                        reading.conversation.load_older();
                    }
                }
            },
            Read { followed, news } = next(&mut readings) => match news {
                ReadNews::Changed(Err(Cause::Line(_)), false) => {}
                ReadNews::Changed(change, _) => {
                    teller.tell(News::Conversation(followed, change.map(Change::from)));
                }
                ReadNews::Suggested(text) => desk.hears_suggestion(teller, followed, text),
                ReadNews::Todos(todos) => teller.tell(News::Todos(followed, todos)),
                ReadNews::Over => readings.retain(|reading| reading.followed != followed),
            },
        }
        let standing = match (lost, unlisted) {
            (Some(Cause::Line(LineTrouble::Lost)), _) => Standing::Lost(None),
            (Some(cause), _) => Standing::Lost(Some(cause.into())),
            (None, Some(cause)) => Standing::Refused(cause.into()),
            (None, None) if listed => Standing::Ready,
            (None, None) if told.is_some() => Standing::Listing,
            (None, None) => continue,
        };
        if told.replace(standing) != Some(standing) {
            teller.tell(News::Standing(standing));
        }
    }
}

async fn passed(moment: Option<Instant>) {
    match moment {
        Some(moment) => sleep_until(moment).await,
        None => pending().await,
    }
}

fn may_ask_again(cause: Cause) -> bool {
    match cause {
        Cause::HostTooOld => false,
        Cause::Line(_)
        | Cause::DifferentHost
        | Cause::HostBusy
        | Cause::Herdr(_)
        | Cause::Refused(_)
        | Cause::NotPaired(_)
        | Cause::OutcomeUnknown
        | Cause::MessageExpired
        | Cause::Unknown => true,
    }
}

impl HostTrouble {
    fn may_pass(self) -> bool {
        match self {
            Self::Removed | Self::TooOld | Self::DifferentHost | Self::IdentityChanged => false,
            Self::Ssh(trouble) => {
                matches!(
                    trouble,
                    SshTrouble::Unreachable
                        | SshTrouble::NotInstalled
                        | SshTrouble::TailscaleOffline
                )
            }
            _ => true,
        }
    }
}

impl From<Cause> for HostTrouble {
    fn from(cause: Cause) -> Self {
        match cause {
            Cause::Line(LineTrouble::HostOffline) => Self::Offline,
            Cause::Line(LineTrouble::HostUnreachable) => Self::Unreachable,
            Cause::Line(LineTrouble::HostNotTrusted) => Self::NotTrusted,
            Cause::Line(LineTrouble::RelayUnreachable) => Self::RelayUnreachable,
            Cause::Line(LineTrouble::RelayBusy) => Self::RelayBusy,
            Cause::Line(LineTrouble::TooManyDevices) => Self::TooManyDevices,
            Cause::Line(LineTrouble::Removed) => Self::Removed,
            Cause::Line(LineTrouble::NotInstalled) => Self::NotInstalled,
            Cause::Line(LineTrouble::NotRunning) => Self::NotRunning,
            Cause::Line(LineTrouble::Ssh(trouble)) => Self::Ssh(trouble),
            Cause::HostTooOld => Self::TooOld,
            Cause::DifferentHost => Self::DifferentHost,
            Cause::HostBusy => Self::Busy,
            Cause::Herdr(HerdrTrouble::Missing) => Self::HerdrMissing,
            Cause::Herdr(HerdrTrouble::Stopped) => Self::HerdrStopped,
            Cause::Herdr(HerdrTrouble::Failed) => Self::HerdrFailed,
            Cause::Line(LineTrouble::Lost)
            | Cause::Refused(_)
            | Cause::NotPaired(_)
            | Cause::OutcomeUnknown
            | Cause::MessageExpired
            | Cause::Unknown => Self::Unknown,
        }
    }
}
