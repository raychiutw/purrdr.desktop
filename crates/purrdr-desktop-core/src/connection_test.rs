use std::cmp::Ordering;
use std::mem::replace;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use jiff::Timestamp;
use jiff::tz::TimeZone;
use purrdr_relay_client::{Connection, ConnectionStatus, Error};
use tokio::time::timeout;

use crate::adding::is_another_host;
use crate::cause::Cause;
use crate::connection_reach::ConnectionReach;
use crate::connections::SignInKey;
use crate::editing::has_moved;
use crate::runner::{Held, Hold};
use crate::secrets::Asking;
use crate::services::{Event, Reach, Reporter};
use crate::tailscale::SigningIn;
use crate::watch::{Finishing, WayIn};
use crate::{
    ConnectionKind, ConnectionMethod, HostId, HostServiceId, HostTrouble, Language, SshTrouble,
    Text,
};

const LONGEST_TEST: Duration = Duration::from_secs(60);
const LONGEST_CONNECT: Duration = Duration::from_secs(25);
const LONGEST_LIST: Duration = Duration::from_secs(15);
const STATUS: &str = "purrdr status";
const UPDATE: &str = "purrdr update";
const TAILSCALE_STATUS: &str = "tailscale status";
const HERDR: &str = "herdr";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectionTest {
    pub host: HostId,
    pub kind: ConnectionKind,
    pub address: Option<String>,
    pub parts: Vec<(LinkPart, PartStatus)>,
    pub finding: Option<Finding>,
    pub is_over: bool,
    began: Timestamp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkPart {
    ThisComputer,
    Network,
    SignIn,
    HostLink,
    RelayService,
    HostOnRelay,
    HostPurrdr,
    Agents,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartStatus {
    Working,
    Problem,
    Testing,
    NotTested,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub headline: Text,
    pub steps: Vec<NextStep>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NextStep {
    pub text: Text,
    pub command: Option<&'static str>,
}

#[derive(Default)]
pub(crate) struct Testing {
    open: Option<Open>,
    last: u64,
}

struct Open {
    number: u64,
    test: ConnectionTest,
    is_paused: bool,
    under_way: Option<Hold>,
}

pub(crate) enum Room {
    Apart,
    Shared(Arc<Connection>),
    Paused,
}

pub(crate) enum Then {
    TakeUp(HostId),
    TryAgain(HostId),
}

pub(crate) struct ToTest {
    pub number: u64,
    pub key: SignInKey,
    pub method: ConnectionMethod,
    pub service: Option<HostServiceId>,
    live: Option<Arc<Connection>>,
}

pub(crate) enum TestNews {
    Connected,
    Over(Result<(), Obstacle>),
}

#[derive(Clone, Copy)]
pub(crate) enum Obstacle {
    SignedOut,
    SignInUnreadable,
    TookTooLong,
    Trouble(HostTrouble),
}

impl LinkPart {
    fn all(kind: ConnectionKind) -> &'static [Self] {
        use LinkPart::*;
        match kind {
            ConnectionKind::ThisComputer => &[ThisComputer, HostPurrdr, Agents],
            ConnectionKind::Https => &[ThisComputer, Network, HostLink, HostPurrdr, Agents],
            ConnectionKind::Ssh => &[ThisComputer, Network, SignIn, HostPurrdr, Agents],
            ConnectionKind::Relay => &[
                ThisComputer,
                Network,
                RelayService,
                HostOnRelay,
                HostPurrdr,
                Agents,
            ],
        }
    }

    fn where_identity_shows(kind: ConnectionKind) -> Self {
        match kind {
            ConnectionKind::ThisComputer => Self::HostPurrdr,
            ConnectionKind::Https => Self::HostLink,
            ConnectionKind::Ssh => Self::SignIn,
            ConnectionKind::Relay => Self::RelayService,
        }
    }

    pub fn name(self) -> Text {
        match self {
            Self::ThisComputer => Text::PartThisComputer,
            Self::Network => Text::PartNetwork,
            Self::SignIn => Text::PartSignIn,
            Self::HostLink => Text::PartHostLink,
            Self::RelayService => Text::PartRelay,
            Self::HostOnRelay => Text::PartHostOnRelay,
            Self::HostPurrdr => Text::PartHostPurrdr,
            Self::Agents => Text::PartAgents,
        }
    }
}

impl PartStatus {
    pub fn name(self) -> Text {
        match self {
            Self::Working => Text::PartWorks,
            Self::Problem => Text::PartHasProblem,
            Self::Testing => Text::PartIsTested,
            Self::NotTested => Text::PartNotTested,
        }
    }
}

impl ConnectionTest {
    fn new(host: HostId, method: &ConnectionMethod, began: Timestamp) -> Self {
        let mut test = Self {
            host,
            kind: method.kind,
            address: method.address.clone(),
            parts: Vec::new(),
            finding: None,
            is_over: false,
            began,
        };
        test.mark_up_to(1, PartStatus::Testing);
        test
    }

    fn mark_up_to(&mut self, place: usize, status: PartStatus) {
        let parts = LinkPart::all(self.kind).iter().enumerate();
        let parts = parts.map(|(index, part)| {
            let status = match index.cmp(&place) {
                Ordering::Less => PartStatus::Working,
                Ordering::Equal => status,
                Ordering::Greater => PartStatus::NotTested,
            };
            (*part, status)
        });
        self.parts = parts.collect();
    }

    fn connected(&mut self) {
        self.mark_up_to(self.parts.len() - 1, PartStatus::Testing);
    }

    fn ends(&mut self, result: Result<(), Obstacle>) {
        let is_connected = self.is_connected();
        self.is_over = true;
        let Err(obstacle) = result else {
            return self.mark_up_to(self.parts.len(), PartStatus::Working);
        };
        let (part, finding) = self.explain(obstacle, is_connected);
        let place = part.and_then(|part| self.parts.iter().position(|(kept, _)| *kept == part));
        match place {
            Some(place) => self.mark_up_to(place, PartStatus::Problem),
            None => self.mark_up_to(0, PartStatus::NotTested),
        }
        self.finding = Some(finding);
    }

    fn is_connected(&self) -> bool {
        self.parts.last().map(|(_, status)| *status) == Some(PartStatus::Testing)
    }

    fn explain(&self, obstacle: Obstacle, is_connected: bool) -> (Option<LinkPart>, Finding) {
        let (part, headline, steps) = match obstacle {
            Obstacle::SignedOut => (
                Some(self.identity()),
                Text::NotSignedInHere,
                vec![self.sign_in_again()],
            ),
            Obstacle::SignInUnreadable => (
                Some(LinkPart::ThisComputer),
                Text::NoSecureStorage,
                vec![say(Text::UnlockStorage)],
            ),
            Obstacle::TookTooLong if is_connected => purrdr_not_answering(),
            Obstacle::TookTooLong => self.over_trouble(self.silence(), is_connected),
            Obstacle::Trouble(trouble) => self.over_trouble(trouble, is_connected),
        };
        (part, Finding { headline, steps })
    }

    fn identity(&self) -> LinkPart {
        LinkPart::where_identity_shows(self.kind)
    }

    fn over_trouble(&self, trouble: HostTrouble, is_connected: bool) -> Found {
        use LinkPart::*;
        let relay = |headline, step| {
            let steps = vec![say(step), say(Text::UseAnotherMethod)];
            (RelayService, headline, steps)
        };
        let (part, headline, steps) = match trouble {
            HostTrouble::Offline => (
                HostOnRelay,
                Text::HostNotOnline,
                vec![run(Text::WakeThenRunToCheck, STATUS)],
            ),
            HostTrouble::Unreachable => self.unreachable(),
            HostTrouble::NotTrusted => (
                self.identity(),
                Text::HostCannotProveItself,
                vec![say(Text::CheckRightHost)],
            ),
            HostTrouble::RelayUnreachable => (
                RelayService,
                Text::RelayUnreachable,
                vec![say(Text::CheckInternet), say(Text::TestAgainLater)],
            ),
            HostTrouble::RelayBusy => relay(Text::RelayBusy, Text::TestAgainLater),
            HostTrouble::TooManyDevices => relay(Text::TooManyDevices, Text::CloseAnotherDevice),
            HostTrouble::Busy => {
                let part = match self.kind {
                    ConnectionKind::Relay => HostOnRelay,
                    _ => HostPurrdr,
                };
                (part, Text::HostBusy, vec![say(Text::TestAgainLater)])
            }
            HostTrouble::Removed => (
                self.identity(),
                Text::ComputerWasRemoved,
                vec![self.sign_in_again()],
            ),
            HostTrouble::TooOld => (
                HostPurrdr,
                Text::PurrdrTooOld,
                vec![run(Text::RunOnTheHost, UPDATE)],
            ),
            HostTrouble::DifferentHost if self.kind == ConnectionKind::Https => (
                HostLink,
                Text::HostCertificateChanged,
                vec![say(Text::CheckHostFirst), say(Text::EditWithNewCode)],
            ),
            HostTrouble::DifferentHost | HostTrouble::IdentityChanged => (
                self.identity(),
                Text::NotTheHostYouAdded,
                vec![say(Text::CheckHostFirst), say(Text::IfChangedOnPurpose)],
            ),
            HostTrouble::NotInstalled => (
                HostPurrdr,
                Text::NoHostService,
                vec![say(Text::NoHostServiceNext)],
            ),
            HostTrouble::NotRunning => (
                HostPurrdr,
                Text::PurrdrNotRunning,
                vec![run(Text::RunAndFollow, STATUS)],
            ),
            HostTrouble::HerdrMissing => (
                Agents,
                Text::HostHasNoHerdr,
                vec![say(Text::InstallHerdrThenTest)],
            ),
            HostTrouble::HerdrStopped => (
                Agents,
                Text::HerdrIsNotRunning,
                vec![run(Text::OpenHerdrThenTest, HERDR)],
            ),
            HostTrouble::HerdrFailed => (
                Agents,
                Text::HerdrDoesNotAnswer,
                vec![say(Text::RestartHerdrThenTest)],
            ),
            HostTrouble::Ssh(trouble) => self.over_ssh(trouble),
            HostTrouble::Unknown if is_connected => {
                let mut steps = vec![say(Text::TestAgain)];
                steps.extend(self.reach_steps());
                (Network, Text::ConnectionDropped, steps)
            }
            HostTrouble::Unknown => return (None, Text::CannotConnect, self.reach_steps()),
        };
        (Some(part), headline, steps)
    }

    fn silence(&self) -> HostTrouble {
        match self.kind {
            ConnectionKind::ThisComputer => HostTrouble::NotRunning,
            ConnectionKind::Https => HostTrouble::Unreachable,
            ConnectionKind::Ssh => HostTrouble::Ssh(SshTrouble::Unreachable),
            ConnectionKind::Relay => HostTrouble::Offline,
        }
    }

    fn over_ssh(&self, trouble: SshTrouble) -> FoundAt {
        let part = LinkPart::SignIn;
        match trouble {
            SshTrouble::NotInstalled => (
                LinkPart::ThisComputer,
                Text::NoSsh,
                vec![say(Text::NoSshHelp)],
            ),
            SshTrouble::Unreachable => {
                (LinkPart::Network, Text::HostUnreachable, self.reach_steps())
            }
            SshTrouble::PasswordRequired | SshTrouble::KeyRefused => (
                part,
                Text::HostRefusesSignIn,
                vec![say(Text::CheckAccountAndKey)],
            ),
            SshTrouble::HostKeyUnknown => (
                part,
                Text::SshRecordMissing,
                vec![say(Text::EditAndSaveToSignIn)],
            ),
            SshTrouble::HostKeyChanged => (
                part,
                Text::SshHostKeyChanged,
                vec![say(Text::CheckHostFirst), say(Text::SshHostKeyChangedHelp)],
            ),
            SshTrouble::TailscaleSignInNeeded => (
                part,
                Text::TailscaleSignInNeeded,
                vec![say(Text::TailscaleSignInNeededNext)],
            ),
            SshTrouble::TailscaleSignInTimedOut => (
                part,
                Text::TailscaleSignInNotFinished,
                vec![say(Text::TailscaleSignInNotFinishedNext)],
            ),
            SshTrouble::TailscaleOffline => (
                LinkPart::Network,
                Text::CannotReachOverTailscale,
                vec![
                    say(Text::CheckTailscaleIsOn),
                    run(Text::RunToCheckTailscale, TAILSCALE_STATUS),
                ],
            ),
            SshTrouble::TailscaleNotAllowed => (
                part,
                Text::TailscaleNotAllowed,
                vec![say(Text::TailscaleNotAllowedNext)],
            ),
        }
    }

    fn reach(&self) -> Option<ConnectionReach> {
        ConnectionReach::of(self.kind, self.address.as_deref()?)
    }

    fn unreachable(&self) -> FoundAt {
        match self.reach() {
            Some(ConnectionReach::SameNetwork) => {
                (LinkPart::Network, Text::HostUnreachable, self.reach_steps())
            }
            _ => (
                LinkPart::HostLink,
                Text::HostDidNotAnswer,
                vec![run(Text::SeeWherePurrdrIs, STATUS)],
            ),
        }
    }

    fn reach_steps(&self) -> Vec<NextStep> {
        let awake = say(Text::KeepHostAwake);
        let nearby = say(Text::SameNetworkAsHost);
        let router = say(Text::SetUpRouter);
        match (self.kind, self.reach()) {
            (ConnectionKind::ThisComputer, _) => vec![run(Text::RunToCheck, STATUS)],
            (ConnectionKind::Relay, _) => vec![say(Text::CheckInternet), awake],
            (_, Some(ConnectionReach::Tailscale)) => vec![
                say(Text::TurnOnTailscale),
                awake,
                run(Text::RunToCheckTailscale, TAILSCALE_STATUS),
            ],
            (_, Some(ConnectionReach::Anywhere)) => vec![awake, router],
            (ConnectionKind::Https, Some(ConnectionReach::SameNetwork)) => {
                vec![
                    say(Text::CheckAddressAndNetwork),
                    awake,
                    run(Text::RunToCheck, STATUS),
                ]
            }
            (ConnectionKind::Ssh, _) => vec![awake, nearby],
            (ConnectionKind::Https, None) => vec![say(Text::CheckAddressAndNetwork), awake],
        }
    }

    fn sign_in_again(&self) -> NextStep {
        say(match self.kind {
            ConnectionKind::Https => Text::EditWithNewCode,
            ConnectionKind::Ssh => Text::EditAndSaveToSignIn,
            ConnectionKind::ThisComputer | ConnectionKind::Relay => Text::AddToSignIn,
        })
    }

    pub fn broken_part(&self) -> Option<LinkPart> {
        let mut parts = self.parts.iter();
        let (part, _) = parts.find(|(_, status)| *status == PartStatus::Problem)?;
        Some(*part)
    }

    pub fn report(&self, version: &str, language: Language) -> String {
        let words = |text: Text| text.in_language(language);
        let (colon, open, close) = match language {
            Language::English => (": ", " (", ")"),
            Language::TraditionalChinese => ("：", "（", "）"),
        };
        let began = self.began.to_zoned_datetime(TimeZone::system());
        let mut lines = vec![
            format!(
                "{} · {}",
                words(Text::ConnectionTestReport),
                began.strftime("%Y-%m-%d %H:%M")
            ),
            words(Text::TestedMethod).replace("{method}", self.kind.name(language)),
        ];
        for (part, status) in &self.parts {
            let problem = self
                .finding
                .as_ref()
                .filter(|_| *status == PartStatus::Problem);
            let because = problem.map_or_else(String::new, |finding| {
                format!("{open}{}{close}", words(finding.headline))
            });
            let (part, status) = (words(part.name()), words(status.name()));
            lines.push(format!("{part}{colon}{status}{because}"));
        }
        if let Some(finding) = &self.finding
            && self.broken_part().is_none()
        {
            lines.push(words(finding.headline).to_owned());
        }
        lines.push(format!("Purrdr {version} · {}", system()));
        lines.join("\n")
    }
}

type FoundAt = (LinkPart, Text, Vec<NextStep>);
type Found = (Option<LinkPart>, Text, Vec<NextStep>);

fn say(text: Text) -> NextStep {
    NextStep {
        text,
        command: None,
    }
}

fn run(text: Text, command: &'static str) -> NextStep {
    NextStep {
        text,
        command: Some(command),
    }
}

fn purrdr_not_answering() -> Found {
    let steps = vec![run(Text::RunToCheck, STATUS)];
    (Some(LinkPart::HostPurrdr), Text::PurrdrDoesNotAnswer, steps)
}

fn system() -> &'static str {
    match std::env::consts::OS {
        "macos" => "macOS",
        "windows" => "Windows",
        "linux" => "Linux",
        other => other,
    }
}

impl Testing {
    pub fn shown(&self) -> Option<ConnectionTest> {
        self.open.as_ref().map(|open| open.test.clone())
    }

    pub fn host(&self) -> Option<&HostId> {
        self.open.as_ref().map(|open| &open.test.host)
    }

    pub fn close(&mut self) -> Option<Then> {
        let open = self.open.take()?;
        open.is_paused.then_some(Then::TakeUp(open.test.host))
    }

    pub fn start(
        &mut self,
        host: &HostId,
        method: &ConnectionMethod,
        service: Option<HostServiceId>,
        room: Room,
        began: Timestamp,
    ) -> (ToTest, Held) {
        self.last += 1;
        let hold = Hold::new();
        let held = hold.held();
        self.open = Some(Open {
            number: self.last,
            test: ConnectionTest::new(host.clone(), method, began),
            is_paused: matches!(room, Room::Paused),
            under_way: Some(hold),
        });
        let to_test = ToTest {
            number: self.last,
            key: SignInKey::of(host, method),
            method: method.clone(),
            service,
            live: match room {
                Room::Shared(connection) => Some(connection),
                Room::Apart | Room::Paused => None,
            },
        };
        (to_test, held)
    }

    pub fn heard(&mut self, number: u64, news: TestNews) -> Option<Then> {
        let open = self.open.as_mut();
        let open = open.filter(|open| open.number == number && !open.test.is_over)?;
        let result = match news {
            TestNews::Connected => {
                open.test.connected();
                return None;
            }
            TestNews::Over(result) => result,
        };
        let works = result.is_ok();
        open.test.ends(result);
        open.under_way = None;
        let host = open.test.host.clone();
        match replace(&mut open.is_paused, false) {
            true => Some(Then::TakeUp(host)),
            false => works.then_some(Then::TryAgain(host)),
        }
    }
}

impl Reach {
    pub async fn test(self, to_test: ToTest, finishing: Finishing, reporter: Reporter) {
        let number = to_test.number;
        let signing_in = self.signing_in.clone();
        let testing = self.test_parts(to_test, finishing, &reporter);
        let result = in_time(LONGEST_TEST, testing, &signing_in).await;
        reporter.report(Event::Tested(number, TestNews::Over(result)));
    }

    async fn test_parts(
        self,
        to_test: ToTest,
        finishing: Finishing,
        reporter: &Reporter,
    ) -> Result<(), Obstacle> {
        let ToTest {
            number,
            key,
            method,
            service,
            live,
        } = to_test;
        let connected = || reporter.report(Event::Tested(number, TestNews::Connected));
        if let Some(live) = live {
            connected();
            return list_chats(&live).await;
        }
        let credentials = self.load(&key, Asking::IfNeeded).await;
        let credentials = credentials.map_err(|_| Obstacle::SignInUnreadable)?;
        let mut credentials = credentials.ok_or(Obstacle::SignedOut)?;
        let signs_in = has_moved(&method, &credentials);
        if signs_in && method.kind != ConnectionKind::Ssh {
            return Err(Obstacle::SignedOut);
        }
        let way = WayIn {
            reach: self,
            key,
            method,
            service,
            finishing,
            reporter: reporter.clone(),
        };
        let longest = if signs_in {
            LONGEST_TEST
        } else {
            LONGEST_CONNECT
        };
        let connecting = async { way.connect(&mut credentials).await.map_err(Obstacle::from) };
        let connection = in_time(longest, connecting, &way.reach.signing_in).await?;
        let answered = connection.host_id().map(HostServiceId::new);
        let result = if is_another_host(way.service.as_ref(), answered.as_ref()) {
            Err(HostTrouble::IdentityChanged.into())
        } else {
            connected();
            list_chats(&connection).await
        };
        connection.close().await;
        result
    }
}

async fn in_time<T>(
    longest: Duration,
    work: impl Future<Output = Result<T, Obstacle>>,
    signing_in: &SigningIn,
) -> Result<T, Obstacle> {
    let done = signing_in.within(longest, work).await;
    done.unwrap_or(Err(Obstacle::TookTooLong))
}

async fn list_chats(connection: &Connection) -> Result<(), Obstacle> {
    let mut statuses = connection.status();
    let mut lost = None;
    let listing = async {
        let mut chats = pin!(connection.chats());
        loop {
            let error = tokio::select! {
                listed = &mut chats => return listed.map(drop).map_err(HostTrouble::of),
                Some(status) = statuses.next() => match status {
                    ConnectionStatus::Connected => {
                        lost = None;
                        continue;
                    }
                    ConnectionStatus::Reconnecting(error) | ConnectionStatus::Ended(error) => error,
                },
            };
            let trouble = HostTrouble::of(error);
            if trouble != HostTrouble::Unknown {
                return Err(trouble);
            }
            lost = Some(trouble);
        }
    };
    match timeout(LONGEST_LIST, listing).await {
        Ok(listed) => listed.map_err(Obstacle::from),
        Err(_) => Err(lost.map_or(Obstacle::TookTooLong, Obstacle::from)),
    }
}

impl HostTrouble {
    fn of(error: Error) -> Self {
        Cause::from(error).into()
    }
}

impl From<HostTrouble> for Obstacle {
    fn from(trouble: HostTrouble) -> Self {
        Self::Trouble(trouble)
    }
}
