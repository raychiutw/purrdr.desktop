use std::collections::{HashMap, HashSet};
use std::fmt;
use std::time::Duration;

use jiff::{Timestamp, ZonedDateTime};
use purrdr_relay_client::{
    CloudflareError, CloudflareToken, Error, HostRelay, HostRelayState, RelaySetupCode,
    relay_service_version,
};
use semver::Version;
use serde::{Deserialize, Serialize};

use crate::connections::{ConnectionKind, SignInKey};
use crate::hidden_relays::HiddenRelays;
use crate::relay_setup::{ForRelay, ReadyRelay, SetupNews, ToSetUp, moment};
use crate::relay_token::KeptToken;
use crate::relay_upkeep::{RelayTended, Tending, ToTend};
use crate::runner::{Hold, Work};
use crate::secrets::SecretStoreFailed;
use crate::{
    Blocked, Host, HostId, HostStatus, RelayAccount, RelayQuota, RelayStep, RelayToken,
    RelayTrouble, RelayUpkeep, Typed,
};

macro_rules! keeps_its_address {
    ($($shown:ident),*) => {
        $(impl fmt::Debug for $shown {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(concat!(stringify!($shown), "(..)"))
            }
        })*
    };
}

keeps_its_address!(
    HiddenRelays,
    KeptRelay,
    RelayAct,
    RelayFarewell,
    RelayOnHost,
    RelayPage,
    RelayQuota,
    RelayService,
    RelaySetup,
    RelaySetupStage
);

const DAY: Duration = Duration::from_hours(24);
const TRY_LATER: Duration = Duration::from_hours(1);
const BETWEEN_ASKS: Duration = Duration::from_secs(3);
const LONGEST_WAIT: Duration = Duration::from_mins(5);

#[derive(Clone, PartialEq, Eq)]
pub enum RelayAct {
    Show(String),
    SetUp,
    RenewToken(String),
    Submit(Typed),
    ChooseAccount(String),
    TryAgain,
    LetUse(Option<HostId>),
    CheckHost,
    MakeNewCode,
    DeleteToken(String),
    DeleteTokenAgain(String),
    Update(String),
    Remove(String),
    DeleteFromCloudflare(String),
    LookAgain(String),
    GoBack,
    Leave,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelayStanding {
    Current,
    HasUpdate,
    NewerThanPurrdr,
    Unknown,
}

#[derive(Clone, PartialEq, Eq)]
pub struct RelayService {
    pub address: String,
    pub version: Option<String>,
    pub standing: RelayStanding,
    pub account: Option<RelayAccount>,
    pub token: Option<RelayToken>,
    pub token_not_deleted: bool,
    pub upkeep: Option<RelayUpkeep>,
    pub hosts: Vec<HostId>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct RelayFarewell {
    pub from: RelayRemoval,
    pub had_token: bool,
    pub stranded: Vec<HostId>,
    address: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelayRemoval {
    ThisComputer,
    Cloudflare,
}

#[derive(Clone, PartialEq, Eq)]
pub enum RelayPage {
    Service(String),
    SetUp(RelaySetup),
    OnHost(RelayOnHost),
}

#[derive(Clone, PartialEq, Eq)]
pub struct RelaySetup {
    pub renews: Option<String>,
    pub stage: RelaySetupStage,
}

#[derive(Clone, PartialEq, Eq)]
pub enum RelaySetupStage {
    EnterToken(Option<RelayTrouble>),
    Looking,
    Working(RelayStep),
    ChooseAccount(Vec<RelayAccount>),
    Failed(RelayTrouble),
    Ready {
        address: String,
        found: Option<String>,
    },
}

#[derive(Clone, PartialEq, Eq)]
pub struct RelayOnHost {
    pub relay: String,
    pub host: Option<HostId>,
    pub stage: RelayOnHostStage,
    pub replaces_another: bool,
    pub is_newly_added: bool,
    code: Typed,
}

impl RelayOnHost {
    pub fn code(&self) -> &str {
        self.code.text()
    }

    pub fn is_unfinished(&self) -> bool {
        !matches!(
            self.stage,
            RelayOnHostStage::Done | RelayOnHostStage::NotAdded(_)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelayOnHostStage {
    Waiting,
    NotYet,
    HostTooOld,
    NotAdded(NotOnRelay),
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotOnRelay {
    ReadOnly,
    ThroughRelay,
    OldMayHaveStopped,
    Unsettled,
}

pub(crate) enum Joined {
    OnRelay { is_new: bool },
    OnAnother,
    NotYet,
    HostTooOld,
    Failed(NotOnRelay),
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct KeptRelay {
    address: String,
    version: Option<String>,
    account: Option<RelayAccount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    token: Option<KeptToken>,
}

pub(crate) struct TokenNews {
    pub account: String,
    pub days_left: i64,
}

pub(crate) struct ToLookAtRelay {
    pub address: String,
}

struct Setup {
    number: u64,
    renews: Option<String>,
    stage: RelaySetupStage,
    token: Typed,
    account: Option<RelayAccount>,
    ready: Option<ReadyRelay>,
    going: Option<Hold>,
}

struct OnHost {
    number: u64,
    shown: RelayOnHost,
    first: Option<HostRelayState>,
    has_changed: bool,
    asks_until: Timestamp,
    is_due: bool,
    may_join: bool,
    is_joining: bool,
}

#[derive(Default)]
pub(crate) struct Relays {
    kept: Vec<KeptRelay>,
    versions: HashMap<String, String>,
    is_unsettled: bool,
    not_deleted: HashSet<String>,
    hidden: HiddenRelays,
    leaving: HashMap<String, (RelayRemoval, bool)>,
    tended: HashMap<String, (u64, RelayUpkeep)>,
    farewell: Option<RelayFarewell>,
    dropped: HashMap<String, Vec<HostId>>,
    service: Option<String>,
    setup: Option<Setup>,
    on_host: Option<OnHost>,
    joining: HashSet<HostId>,
    looked_for: HashSet<SignInKey>,
    checks: HashMap<String, Timestamp>,
    until_due: Option<(Timestamp, Hold)>,
    last: u64,
}

fn later(now: Timestamp, wait: Duration) -> Timestamp {
    now.checked_add(wait).unwrap_or(Timestamp::MAX)
}

fn standing(version: Option<&str>) -> RelayStanding {
    let latest = relay_service_version();
    let Some(version) = version else {
        return RelayStanding::Unknown;
    };
    match (Version::parse(version), Version::parse(latest)) {
        _ if version == latest => RelayStanding::Current,
        (Ok(version), Ok(latest)) if version > latest => RelayStanding::NewerThanPurrdr,
        _ => RelayStanding::HasUpdate,
    }
}

fn is_set(state: HostRelayState) -> bool {
    !matches!(
        state,
        HostRelayState::NotConfigured | HostRelayState::Disabled
    )
}

fn used_by(address: &str, hosts: &[Host]) -> Vec<HostId> {
    let uses = |host: &&Host| host.relays().any(|relay| relay == address);
    let using = hosts.iter().filter(uses);
    using.map(|host| host.id.clone()).collect()
}

impl Relays {
    pub fn new(kept: Vec<KeptRelay>, hidden: HiddenRelays, is_unsettled: bool) -> Self {
        Self {
            kept,
            hidden,
            is_unsettled,
            ..Self::default()
        }
    }

    pub fn kept(&self) -> &[KeptRelay] {
        &self.kept
    }

    pub fn hidden(&self) -> &HiddenRelays {
        &self.hidden
    }

    pub fn farewell(&self, hosts: &[Host]) -> Option<RelayFarewell> {
        let mut farewell = self.farewell.clone()?;
        if farewell.from == RelayRemoval::Cloudflare {
            let stranded = hosts.iter();
            let stranded = stranded.filter(|host| host.needs_relay(&farewell.address));
            farewell.stranded = stranded.map(|host| host.id.clone()).collect();
        }
        Some(farewell)
    }

    pub fn is_unsettled(&self) -> bool {
        self.is_unsettled
    }

    fn at(&mut self, address: &str) -> Option<&mut KeptRelay> {
        self.kept.iter_mut().find(|kept| kept.address == address)
    }

    fn of(&mut self, account: &str) -> Option<&mut KeptRelay> {
        let is_there = |kept: &&mut KeptRelay| {
            let kept = kept.account.as_ref();
            kept.is_some_and(|kept| kept.id == account)
        };
        self.kept.iter_mut().find(is_there)
    }

    pub fn address_of(&self, account: &str) -> Option<&str> {
        let mut kept = self.kept.iter();
        let found = kept.find(|kept| kept.account.as_ref().is_some_and(|it| it.id == account));
        found.map(|kept| kept.address.as_str())
    }

    pub fn services(&self, hosts: &[Host], now: &ZonedDateTime) -> Vec<RelayService> {
        let mut services: Vec<_> = self.kept.iter().map(|kept| kept.shown(now)).collect();
        for address in hosts.iter().flat_map(Host::relays) {
            let is_shown = services.iter().any(|service| service.address == address);
            if !is_shown && !self.hidden.has(address) {
                let version = self.versions.get(address).cloned();
                services.push(RelayService {
                    address: address.to_owned(),
                    standing: standing(version.as_deref()),
                    version,
                    account: None,
                    token: None,
                    token_not_deleted: false,
                    upkeep: None,
                    hosts: Vec::new(),
                });
            }
        }
        for service in &mut services {
            service.hosts = used_by(&service.address, hosts);
            service.token_not_deleted = self.not_deleted.contains(&service.address);
            let tended = self.tended.get(&service.address);
            service.upkeep = tended.map(|(_, upkeep)| upkeep.clone());
        }
        services
    }

    pub fn page(&self) -> Option<RelayPage> {
        if let Some(on_host) = &self.on_host {
            return Some(RelayPage::OnHost(on_host.shown.clone()));
        }
        if let Some(setup) = &self.setup {
            return Some(RelayPage::SetUp(RelaySetup {
                renews: setup.renews.clone(),
                stage: setup.stage.clone(),
            }));
        }
        self.service.clone().map(RelayPage::Service)
    }

    pub fn act(&mut self, act: RelayAct, hosts: &[Host], now: Timestamp) -> Vec<Work> {
        match act {
            RelayAct::Show(address) => return self.show(address),
            RelayAct::SetUp => self.open_setup(None),
            RelayAct::RenewToken(address) => self.open_setup(Some(address)),
            RelayAct::Submit(token) => {
                if let Some(setup) = &mut self.setup {
                    setup.token = token;
                    setup.account = None;
                    return self.go().into_iter().collect();
                }
            }
            RelayAct::ChooseAccount(id) => {
                if let Some(setup) = &mut self.setup
                    && let RelaySetupStage::ChooseAccount(accounts) = &setup.stage
                    && let Some(chosen) = accounts.iter().find(|account| account.id == id)
                {
                    setup.account = Some(chosen.clone());
                    return self.go().into_iter().collect();
                }
            }
            RelayAct::TryAgain => return self.go().into_iter().collect(),
            RelayAct::LetUse(host) => self.open_on_host(host, hosts, now),
            RelayAct::CheckHost => {
                if let Some(on_host) = &mut self.on_host {
                    on_host.shown.stage = RelayOnHostStage::Waiting;
                    on_host.asks_until = later(now, LONGEST_WAIT);
                    on_host.is_due = true;
                    on_host.has_changed = true;
                }
            }
            RelayAct::MakeNewCode => {
                if let Some(on_host) = self.on_host.take() {
                    self.open_on_host(on_host.shown.host, hosts, now);
                }
            }
            RelayAct::DeleteToken(address) | RelayAct::Remove(address)
                if self.is_busy(&address) => {}
            RelayAct::DeleteToken(address) => {
                self.leaving.remove(&address);
                return self.delete_token(address).into_iter().collect();
            }
            RelayAct::DeleteTokenAgain(address) => {
                return self.delete_token(address).into_iter().collect();
            }
            RelayAct::Remove(address) => return self.remove(address, RelayRemoval::ThisComputer),
            RelayAct::Update(address) => {
                let dropped = hosts.iter().filter(|host| host.connects_through(&address));
                let dropped = dropped.map(|host| host.id.clone()).collect();
                return self.tend(address, Tending::Update, dropped);
            }
            RelayAct::DeleteFromCloudflare(address) => {
                return self.tend(address, Tending::Delete, Vec::new());
            }
            RelayAct::LookAgain(address) => {
                let tended = self.tended.get(&address).map(|(_, upkeep)| upkeep);
                let tending = match tended {
                    Some(RelayUpkeep::NotSureUpdated) => Tending::LookIfUpdated,
                    Some(RelayUpkeep::NotSureDeleted) => Tending::LookIfDeleted,
                    _ => return Vec::new(),
                };
                return self.tend(address, tending, Vec::new());
            }
            RelayAct::GoBack => self.go_back(),
            RelayAct::Leave => {
                self.leave();
                self.put_results_away();
            }
        }
        Vec::new()
    }

    pub fn leave(&mut self) {
        self.on_host = None;
        self.setup = None;
        self.service = None;
    }

    fn put_results_away(&mut self) {
        self.farewell = None;
        self.tended
            .retain(|_, (_, upkeep)| upkeep.is_under_way() || upkeep.is_unsure());
    }

    fn delete_token(&mut self, address: String) -> Option<Work> {
        self.not_deleted.remove(&address);
        let account = self.at(&address)?.account.clone()?;
        Some(Work::DeleteRelayToken(address, account.id))
    }

    fn remove(&mut self, address: String, from: RelayRemoval) -> Vec<Work> {
        let had_token = self.at(&address).is_some_and(|kept| kept.token.is_some());
        self.leaving.insert(address.clone(), (from, had_token));
        if had_token {
            return self.delete_token(address).into_iter().collect();
        }
        self.say_farewell(&address);
        Vec::new()
    }

    fn say_farewell(&mut self, address: &str) {
        let Some((from, had_token)) = self.leaving.remove(address) else {
            return;
        };
        self.kept.retain(|kept| kept.address != address);
        self.tended.remove(address);
        self.hidden.hide(address);
        if self.service.as_deref() == Some(address) {
            self.leave();
        }
        self.farewell = Some(RelayFarewell {
            from,
            had_token,
            stranded: Vec::new(),
            address: address.to_owned(),
        });
    }

    fn is_busy(&self, address: &str) -> bool {
        let tended = self.tended.get(address);
        tended.is_some_and(|(_, upkeep)| upkeep.is_under_way())
    }

    fn tend(&mut self, address: String, tending: Tending, dropped: Vec<HostId>) -> Vec<Work> {
        if self.is_busy(&address) {
            return Vec::new();
        }
        let kept = self.at(&address).filter(|kept| kept.token.is_some());
        let Some((account, known_version)) =
            kept.and_then(|kept| Some((kept.account.clone()?.id, kept.version.clone())))
        else {
            return Vec::new();
        };
        self.last += 1;
        let upkeep = match tending {
            Tending::Update => RelayUpkeep::Updating,
            Tending::Delete => RelayUpkeep::Deleting,
            Tending::LookIfUpdated | Tending::LookIfDeleted => RelayUpkeep::Looking,
        };
        if tending == Tending::Update {
            self.dropped.insert(address.clone(), dropped);
        }
        self.tended.insert(address.clone(), (self.last, upkeep));
        vec![Work::TendRelay(ToTend {
            number: self.last,
            address,
            account,
            known_version,
            tending,
        })]
    }

    pub fn was_tended(&mut self, number: u64, address: String, tended: RelayTended) -> Vec<Work> {
        let last = self.tended.get(&address).map(|(number, _)| *number);
        if last != Some(number) {
            return Vec::new();
        }
        let upkeep = match tended {
            RelayTended::Deleted => {
                self.tended
                    .insert(address.clone(), (number, RelayUpkeep::NotInCloudflare));
                return self.remove(address, RelayRemoval::Cloudflare);
            }
            RelayTended::Updated(version) => {
                if let Some(kept) = self.at(&address) {
                    kept.version = Some(version.clone());
                }
                let dropped = self.dropped.remove(&address).unwrap_or_default();
                RelayUpkeep::Updated { version, dropped }
            }
            RelayTended::NotUpdated => RelayUpkeep::NotUpdated,
            RelayTended::NotSureUpdated => RelayUpkeep::NotSureUpdated,
            RelayTended::NotDeleted => RelayUpkeep::NotDeleted,
            RelayTended::NotSureDeleted => RelayUpkeep::NotSureDeleted,
            RelayTended::NotThere => RelayUpkeep::NotInCloudflare,
        };
        self.tended.insert(address, (number, upkeep));
        Vec::new()
    }

    fn go_back(&mut self) {
        if self.on_host.take().is_none() && self.setup.take().is_none() {
            self.service = None;
            self.put_results_away();
        }
    }

    pub fn show(&mut self, address: String) -> Vec<Work> {
        self.leave();
        self.farewell = None;
        self.service = Some(address.clone());
        vec![Work::LookAtRelay(ToLookAtRelay { address })]
    }

    fn open_setup(&mut self, renews: Option<String>) {
        self.last += 1;
        self.on_host = None;
        self.farewell = None;
        self.setup = Some(Setup {
            number: self.last,
            renews,
            stage: RelaySetupStage::EnterToken(None),
            token: Typed::default(),
            account: None,
            ready: None,
            going: None,
        });
    }

    fn go(&mut self) -> Option<Work> {
        self.last += 1;
        let setup = self.setup.as_mut()?;
        if setup.token.text().trim().is_empty() {
            return None;
        }
        setup.number = self.last;
        if let Some(ready) = &setup.ready {
            setup.stage = RelaySetupStage::Working(RelayStep::TurnOn);
            return Some(Work::KeepRelayToken(
                setup.number,
                Box::new(ready.clone()),
                setup.token.clone(),
            ));
        }
        setup.stage = match self.is_unsettled {
            true => RelaySetupStage::Looking,
            false => RelaySetupStage::Working(RelayStep::CheckToken),
        };
        let relay = match &setup.renews {
            Some(address) => ForRelay::At(address.clone()),
            None => ForRelay::New {
                known_version: self
                    .kept
                    .iter()
                    .find(|kept| setup.account.is_some() && kept.account == setup.account)
                    .and_then(|kept| kept.version.clone()),
                account: setup.account.clone(),
            },
        };
        let hold = Hold::new();
        let to_set_up = ToSetUp {
            number: setup.number,
            token: setup.token.clone(),
            relay,
        };
        let work = Work::SetUpRelay(to_set_up, hold.held());
        setup.going = Some(hold);
        Some(work)
    }

    pub fn heard(&mut self, number: u64, news: SetupNews) -> Option<Work> {
        let setup = self.setup.as_mut()?;
        if setup.number != number {
            return None;
        }
        match news {
            SetupNews::Step(step) => {
                let is_looking = setup.stage == RelaySetupStage::Looking;
                if !is_looking || step >= RelayStep::SetUp {
                    setup.stage = RelaySetupStage::Working(step);
                }
                self.is_unsettled |= setup.renews.is_none() && step >= RelayStep::PrepareAddress;
            }
            SetupNews::LooksAgain => setup.stage = RelaySetupStage::Looking,
            SetupNews::ChooseAccount(accounts) => {
                setup.stage = RelaySetupStage::ChooseAccount(accounts);
            }
            SetupNews::Failed(trouble) => {
                setup.going = None;
                if trouble.needs_another_token() {
                    setup.token = Typed::default();
                    setup.stage = RelaySetupStage::EnterToken(Some(trouble));
                } else {
                    setup.stage = RelaySetupStage::Failed(trouble);
                }
            }
            SetupNews::Ready(ready) => {
                setup.going = None;
                setup.ready = Some(ready.clone());
                let token = setup.token.clone();
                return Some(Work::KeepRelayToken(number, Box::new(ready), token));
            }
        }
        None
    }

    pub fn token_kept(
        &mut self,
        number: u64,
        ready: &ReadyRelay,
        kept: Result<(), SecretStoreFailed>,
        now: &ZonedDateTime,
    ) {
        if kept.is_ok() {
            self.record(ready, now);
        }
        let setup = self.setup.as_mut().filter(|setup| setup.number == number);
        let Some(setup) = setup else {
            return;
        };
        if kept.is_err() {
            setup.stage = RelaySetupStage::Failed(RelayTrouble::TokenNotSaved);
            return;
        }
        if setup.renews.is_some() {
            self.setup = None;
            return;
        }
        setup.token = Typed::default();
        setup.stage = RelaySetupStage::Ready {
            address: ready.address.clone(),
            found: ready.version.clone().filter(|_| ready.was_there),
        };
    }

    fn record(&mut self, ready: &ReadyRelay, now: &ZonedDateTime) {
        self.is_unsettled = false;
        self.not_deleted.remove(&ready.address);
        self.leaving.remove(&ready.address);
        self.tended.remove(&ready.address);
        self.hidden.show(&ready.address);
        self.checks.remove(&ready.account.id);
        let relay = KeptRelay {
            address: ready.address.clone(),
            version: ready.version.clone(),
            account: Some(ready.account.clone()),
            token: Some(KeptToken::new(ready.expires_at, now)),
        };
        let mut kept = self.kept.iter();
        let place = kept.position(|kept| {
            let account = kept.account.as_ref();
            kept.address == relay.address || account.is_some_and(|it| it.id == ready.account.id)
        });
        match place {
            Some(place) => self.kept[place] = relay,
            None => self.kept.push(relay),
        }
    }

    pub fn token_deleted(&mut self, address: &str, deleted: Result<(), SecretStoreFailed>) {
        match deleted {
            Ok(()) => {
                if let Some(kept) = self.at(address) {
                    kept.token = None;
                }
                self.say_farewell(address);
            }
            Err(SecretStoreFailed) => {
                self.not_deleted.insert(address.to_owned());
            }
        }
    }

    pub fn looked_at(&mut self, address: &str, version: Option<String>) {
        let Some(version) = version else {
            return;
        };
        match self.at(address) {
            Some(kept) => kept.version = Some(version),
            None => {
                self.versions.insert(address.to_owned(), version);
            }
        }
    }

    pub fn look_for_again(&mut self, key: &SignInKey) {
        self.looked_for.remove(key);
    }

    pub fn paired_again(&mut self) {
        self.looked_for.clear();
    }

    pub fn follow(&mut self, hosts: &[Host], now: &ZonedDateTime) -> Vec<Work> {
        let mut works = Vec::new();
        let is_settled = |host: &&Host| {
            !matches!(
                host.status,
                HostStatus::Connecting | HostStatus::CredentialsUnreadable
            )
        };
        for host in hosts.iter().filter(is_settled) {
            for method in host.connections.all() {
                let key = SignInKey::of(&host.id, method);
                let is_unknown = method.kind == ConnectionKind::Relay && method.relay.is_none();
                if is_unknown && self.looked_for.insert(key.clone()) {
                    works.push(Work::FindRelay(key));
                }
            }
        }
        let mut methods = hosts.iter().flat_map(|host| host.connections.all());
        if methods.all(|method| method.kind != ConnectionKind::Relay || method.relay.is_some()) {
            self.hidden.keep_only(hosts.iter().flat_map(Host::relays));
        }
        if let Some(address) = &self.service
            && self.kept.iter().all(|kept| kept.address != *address)
            && used_by(address, hosts).is_empty()
        {
            self.service = None;
        }
        let is_gone = |host: &HostId| hosts.iter().all(|kept| kept.id != *host);
        let on_host = self.on_host.as_ref();
        if on_host.is_some_and(|on_host| on_host.shown.host.as_ref().is_some_and(is_gone)) {
            self.on_host = None;
        }
        let at = now.timestamp();
        for kept in &self.kept {
            if let Some((account, token)) = kept.with_token()
                && self.next_check(account, token) <= at
            {
                works.push(Work::CheckRelayToken(account.to_owned()));
            }
        }
        for work in &works {
            if let Work::CheckRelayToken(account) = work {
                self.checks.insert(account.clone(), later(at, TRY_LATER));
            }
        }
        works.extend(self.wait_until_due(now));
        works
    }

    fn next_check(&self, account: &str, token: &KeptToken) -> Timestamp {
        let daily = later(token.checked_at, DAY);
        self.checks
            .get(account)
            .map_or(daily, |later| daily.max(*later))
    }

    fn wait_until_due(&mut self, now: &ZonedDateTime) -> Option<Work> {
        let tokens = self.kept.iter().filter_map(KeptRelay::with_token);
        let due = tokens.flat_map(|(account, token)| {
            let check = self.next_check(account, token);
            [Some(check), token.next_news(now)]
        });
        let due = due.flatten().min();
        if self.until_due.as_ref().map(|(at, _)| *at) == due {
            return None;
        }
        self.until_due = due.map(|at| (at, Hold::new()));
        let (at, hold) = self.until_due.as_ref()?;
        Some(Work::WaitForRelays(*at, hold.held()))
    }

    pub fn is_due(&mut self) {
        self.until_due = None;
    }

    pub fn token_checked(
        &mut self,
        account: &str,
        checked: Result<CloudflareToken, CloudflareError>,
        now: &ZonedDateTime,
    ) {
        let Some(token) = self.of(account).and_then(|kept| kept.token.as_mut()) else {
            return;
        };
        match checked {
            Ok(checked) => token.works(moment(checked.expires_at.as_deref()), now),
            Err(CloudflareError::TokenRejected | CloudflareError::TokenInactive) => {
                token.stopped_working(now);
            }
            Err(_) => return,
        }
        self.checks.remove(account);
    }

    pub fn token_is_gone(&mut self, account: &str) {
        if let Some(kept) = self.of(account) {
            kept.token = None;
        }
    }

    pub fn take_news(&mut self, now: &ZonedDateTime) -> Vec<TokenNews> {
        let kept = self.kept.iter_mut();
        let news = kept.filter_map(|kept| {
            Some(TokenNews {
                days_left: kept.token.as_mut()?.take_news(now)?,
                account: kept.account.as_ref()?.id.clone(),
            })
        });
        news.collect()
    }

    pub fn with_notices(&self, now: &ZonedDateTime) -> Vec<&str> {
        let kept = self.kept.iter().filter_map(KeptRelay::with_token);
        let noticed = kept.filter(|(_, token)| token.shown(now).notice.is_some());
        noticed.map(|(account, _)| account).collect()
    }

    fn open_on_host(&mut self, host: Option<HostId>, hosts: &[Host], now: Timestamp) {
        let ready = self.setup.as_ref().and_then(|setup| match &setup.stage {
            RelaySetupStage::Ready { address, .. } => Some(address.clone()),
            _ => None,
        });
        let Some(relay) = ready.or_else(|| self.service.clone()) else {
            return;
        };
        let Ok(code) = RelaySetupCode::new(&relay) else {
            return;
        };
        let mut read_only = hosts
            .iter()
            .filter(|host| host.blocks_new_relay() == Some(Blocked::ReadOnly));
        let is_read_only = read_only.any(|read_only| Some(&read_only.id) == host.as_ref());
        self.last += 1;
        self.on_host = Some(OnHost {
            number: self.last,
            is_due: host.is_some() && !is_read_only,
            may_join: false,
            is_joining: false,
            shown: RelayOnHost {
                relay,
                host,
                stage: match is_read_only {
                    true => RelayOnHostStage::NotAdded(NotOnRelay::ReadOnly),
                    false => RelayOnHostStage::Waiting,
                },
                replaces_another: false,
                is_newly_added: false,
                code: Typed::new(code.to_secret_string()),
            },
            first: None,
            has_changed: false,
            asks_until: later(now, LONGEST_WAIT),
        });
    }

    pub fn host_to_ask(&mut self) -> Option<(HostId, u64)> {
        let on_host = self.on_host.as_mut().filter(|on_host| on_host.is_due)?;
        on_host.is_due = false;
        Some((on_host.shown.host.clone()?, on_host.number))
    }

    pub fn ask_host_later(&mut self, number: u64) -> Option<Work> {
        let on_host = self.on_host.as_ref();
        let is_current = on_host.is_some_and(|on_host| on_host.number == number);
        is_current.then_some(Work::WaitForRelayOnHost(number, BETWEEN_ASKS))
    }

    pub fn host_is_away(&mut self, number: u64) -> Option<Work> {
        self.ask_host_later(number)
    }

    pub fn waited_for_host(&mut self, number: u64, now: Timestamp) {
        let on_host = self.on_host.as_mut();
        let Some(on_host) = on_host.filter(|on_host| on_host.number == number) else {
            return;
        };
        if on_host.shown.stage != RelayOnHostStage::Waiting {
            return;
        }
        if now >= on_host.asks_until {
            on_host.shown.stage = RelayOnHostStage::NotYet;
        } else {
            on_host.is_due = true;
        }
    }

    pub fn host_answered(
        &mut self,
        number: u64,
        answer: Result<HostRelay, Error>,
        hosts: &[Host],
    ) -> Option<Work> {
        let on_host = self.on_host.as_mut()?;
        let is_over = on_host.shown.stage != RelayOnHostStage::Waiting;
        if on_host.number != number || on_host.is_joining || is_over {
            return None;
        }
        let state = match answer {
            Ok(relay) => relay.state,
            Err(Error::HostTooOld) => {
                on_host.shown.stage = RelayOnHostStage::HostTooOld;
                return None;
            }
            Err(_) => return self.host_is_away(number),
        };
        let is_connected = state == HostRelayState::Connected;
        on_host.has_changed |= !is_connected || on_host.first.is_some_and(|first| !is_set(first));
        if on_host.first.is_none() {
            on_host.first = Some(state);
            let is_set = is_set(state);
            let shown = &on_host.shown;
            let using = used_by(&shown.relay, hosts);
            let uses_this = shown.host.as_ref().is_some_and(|host| using.contains(host));
            on_host.shown.replaces_another = is_set && !uses_this;
        }
        if is_connected && on_host.has_changed {
            on_host.may_join = true;
            return None;
        }
        self.ask_host_later(number)
    }

    pub fn host_to_join(&mut self) -> Option<(HostId, u64, String)> {
        let on_host = self.on_host.as_mut().filter(|on_host| on_host.may_join)?;
        let shown = &on_host.shown;
        let host = shown.host.as_ref();
        let host = host.filter(|host| !self.joining.contains(*host))?;
        on_host.may_join = false;
        on_host.is_joining = true;
        Some((host.clone(), on_host.number, shown.relay.clone()))
    }

    pub fn starts_joining(&mut self, host: &HostId) -> bool {
        self.joining.insert(host.clone())
    }

    pub fn has_joined(&mut self, host: &HostId) {
        self.joining.remove(host);
    }

    pub fn is_on_host(&self, number: u64) -> bool {
        let on_host = self.on_host.as_ref();
        on_host.is_some_and(|on_host| on_host.number == number)
    }

    pub fn lets_use(&self, number: u64, relay: &str) -> bool {
        let on_host = self.on_host.as_ref();
        on_host.is_some_and(|on_host| on_host.number == number && on_host.shown.relay == relay)
    }

    pub fn joined(&mut self, number: u64, host: &HostId, joined: Joined) -> Option<Work> {
        self.has_joined(host);
        let on_host = self.on_host.as_mut();
        let on_host = on_host.filter(|on_host| on_host.number == number)?;
        on_host.is_joining = false;
        match joined {
            Joined::OnRelay { is_new } => {
                on_host.shown.stage = RelayOnHostStage::Done;
                on_host.shown.is_newly_added = is_new;
                on_host.shown.code = Typed::default();
            }
            Joined::OnAnother => {
                on_host.first = Some(HostRelayState::Connected);
                on_host.has_changed = false;
                on_host.shown.replaces_another = true;
                return self.ask_host_later(number);
            }
            Joined::NotYet => return self.ask_host_later(number),
            Joined::HostTooOld => on_host.shown.stage = RelayOnHostStage::HostTooOld,
            Joined::Failed(why) => on_host.shown.stage = RelayOnHostStage::NotAdded(why),
        }
        None
    }
}

impl KeptRelay {
    fn with_token(&self) -> Option<(&str, &KeptToken)> {
        let account = self.account.as_ref()?;
        Some((&account.id, self.token.as_ref()?))
    }

    fn shown(&self, now: &ZonedDateTime) -> RelayService {
        RelayService {
            address: self.address.clone(),
            version: self.version.clone(),
            standing: standing(self.version.as_deref()),
            account: self.account.clone(),
            token: self.token.as_ref().map(|token| token.shown(now)),
            token_not_deleted: false,
            upkeep: None,
            hosts: Vec::new(),
        }
    }
}
