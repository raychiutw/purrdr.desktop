use std::time::Duration;

use tokio::time::Instant;

use crate::connections::{ConnectionId, Connections};
use crate::{HostStatus, HostTrouble, SshTrouble};

const TRIES: u32 = 2;
const FIRST_PAUSE: Duration = Duration::from_secs(5);
const LONGEST_PAUSE: Duration = Duration::from_secs(60);
const LIMIT_LASTS: Duration = Duration::from_secs(5 * 60);
const LOCK_LASTS: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pause {
    ForNow,
    UntilFixed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MethodTrouble {
    pub method: ConnectionId,
    pub why: HostStatus,
    pub pause: Option<Pause>,
    pub is_old: bool,
}

#[derive(Default)]
pub(crate) struct Backup {
    instead: Option<ConnectionId>,
    failures: u32,
    tried: Vec<ConnectionId>,
    rounds: u32,
    is_up: bool,
    troubles: Vec<Known>,
}

struct Known {
    method: ConnectionId,
    why: HostStatus,
    rests: Rests,
    is_old: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Rests {
    No,
    Until(Instant),
    UntilFixed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Happened {
    Connected,
    Dropped,
    TookLong(HostStatus),
    Failed(HostStatus),
}

#[must_use]
pub(crate) enum Next {
    Stay,
    Try { after: Duration },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Meaning {
    Passing,
    Limited,
    Locked,
    NeedsFixing,
    NotTheConnection,
}

impl Meaning {
    fn of(why: HostStatus) -> Self {
        use HostTrouble::*;
        let trouble = match why {
            HostStatus::Troubled(trouble) => trouble,
            HostStatus::CredentialsMissing => return Self::NeedsFixing,
            HostStatus::CredentialsUnreadable => return Self::Locked,
            HostStatus::Connecting
            | HostStatus::Connected
            | HostStatus::Reconnecting
            | HostStatus::Removing
            | HostStatus::NotRemoved => return Self::Passing,
        };
        match trouble {
            Offline | Unreachable | NotTrusted | RelayUnreachable | NotInstalled | NotRunning
            | Unknown => Self::Passing,
            Ssh(SshTrouble::Unreachable | SshTrouble::TailscaleOffline) => Self::Passing,
            RelayBusy | TooManyDevices => Self::Limited,
            Removed | DifferentHost | IdentityChanged | Ssh(_) => Self::NeedsFixing,
            Busy | TooOld | HerdrMissing | HerdrStopped | HerdrFailed => Self::NotTheConnection,
        }
    }
}

impl HostTrouble {
    pub(crate) fn is_a_limit(self) -> bool {
        Meaning::of(HostStatus::Troubled(self)) == Meaning::Limited
    }
}

fn waits_for_me(why: HostStatus) -> bool {
    matches!(Meaning::of(why), Meaning::NeedsFixing | Meaning::Locked)
}

pub(crate) fn still_answers(why: HostStatus) -> bool {
    Meaning::of(why) == Meaning::NotTheConnection
}

impl Backup {
    pub fn in_use<'a>(&'a self, connections: &'a Connections) -> &'a ConnectionId {
        let current = &connections.current().id;
        self.instead.as_ref().unwrap_or(current)
    }

    pub fn is_instead(&self) -> bool {
        self.instead.is_some()
    }

    pub fn needs_fixing(&self, why: HostStatus, connections: &Connections) -> bool {
        let mut candidates = connections.candidates();
        waits_for_me(why)
            && (!connections.tries_others()
                || candidates.all(|method| {
                    let known = self.known(&method.id);
                    known.is_some_and(|known| waits_for_me(known.why))
                }))
    }

    pub fn troubles(&self) -> Vec<MethodTrouble> {
        let known = self.troubles.iter();
        known
            .map(|known| MethodTrouble {
                method: known.method.clone(),
                why: known.why,
                pause: match known.rests {
                    Rests::No => None,
                    Rests::Until(_) => Some(Pause::ForNow),
                    Rests::UntilFixed => Some(Pause::UntilFixed),
                },
                is_old: known.is_old,
            })
            .collect()
    }

    pub fn happened(&mut self, what: Happened, now: Instant, connections: &Connections) -> Next {
        if !connections.tries_others() {
            return Next::Stay;
        }
        let was_up = std::mem::replace(&mut self.is_up, what == Happened::Connected);
        match what {
            Happened::Connected => {
                let in_use = self.in_use(connections).clone();
                self.forget_trouble(&in_use);
                self.troubles.retain(|known| !known.is_old);
                self.count_again();
                Next::Stay
            }
            Happened::Dropped => self.begin_from_first(now, connections),
            Happened::TookLong(why) => {
                self.note(why, Rests::No, connections);
                self.next(now, connections)
            }
            Happened::Failed(why) => match Meaning::of(why) {
                Meaning::NotTheConnection => Next::Stay,
                Meaning::Passing if was_up => self.begin_from_first(now, connections),
                Meaning::Passing => {
                    self.note(why, Rests::No, connections);
                    self.failures += 1;
                    if self.failures < TRIES {
                        return Next::Stay;
                    }
                    self.next(now, connections)
                }
                Meaning::Limited => {
                    self.note(why, Rests::Until(now + LIMIT_LASTS), connections);
                    self.next(now, connections)
                }
                Meaning::Locked => {
                    self.note(why, Rests::Until(now + LOCK_LASTS), connections);
                    self.next(now, connections)
                }
                Meaning::NeedsFixing => {
                    self.note(why, Rests::UntilFixed, connections);
                    self.next(now, connections)
                }
            },
        }
    }

    fn begin_from_first(&mut self, now: Instant, connections: &Connections) -> Next {
        self.count_again();
        let first = connections.candidates().map(|method| &method.id);
        match first.into_iter().find(|id| self.is_usable(id, now)) {
            Some(first) if first != self.in_use(connections) => {
                self.go_to(first, connections, Duration::ZERO)
            }
            _ => Next::Stay,
        }
    }

    fn next(&mut self, now: Instant, connections: &Connections) -> Next {
        let in_use = self.in_use(connections).clone();
        let candidates = connections.candidates().map(|method| &method.id);
        let (usable, resting): (Vec<_>, Vec<_>) =
            candidates.partition(|id| self.is_usable(id, now));
        self.tried.push(in_use.clone());
        if let Some(fresh) = usable.iter().find(|id| !self.tried.contains(id)) {
            return self.go_to(fresh, connections, Duration::ZERO);
        }
        self.tried.clear();
        match usable[..] {
            [] if self.rests(&in_use) == Rests::UntilFixed => {
                let ends = |id: &&ConnectionId| match self.rests(id) {
                    Rests::Until(end) => Some(end),
                    Rests::No | Rests::UntilFixed => None,
                };
                let soonest = resting.into_iter().filter(|id| ends(id).is_some());
                match soonest.min_by_key(ends) {
                    Some(soonest) => {
                        let after = ends(&soonest).map_or(Duration::ZERO, |end| end - now);
                        self.go_to(soonest, connections, after)
                    }
                    None => Next::Stay,
                }
            }
            [] => Next::Stay,
            [only] if *only == in_use => Next::Stay,
            [first, ..] => {
                let after = FIRST_PAUSE * (1 << self.rounds.min(4));
                self.rounds += 1;
                self.go_to(first, connections, after.min(LONGEST_PAUSE))
            }
        }
    }

    fn go_to(&mut self, id: &ConnectionId, connections: &Connections, after: Duration) -> Next {
        let is_current = connections.current().id == *id;
        self.instead = (!is_current).then(|| id.clone());
        self.failures = 0;
        Next::Try { after }
    }

    fn count_again(&mut self) {
        self.failures = 0;
        self.rounds = 0;
        self.tried.clear();
    }

    fn note(&mut self, why: HostStatus, rests: Rests, connections: &Connections) {
        let method = self.in_use(connections).clone();
        self.forget_trouble(&method);
        self.troubles.push(Known {
            method,
            why,
            rests,
            is_old: false,
        });
    }

    pub fn has_failed(&self, id: &ConnectionId) -> bool {
        self.known(id).is_some()
    }

    fn known(&self, id: &ConnectionId) -> Option<&Known> {
        let mut known = self.troubles.iter();
        known.find(|known| known.method == *id && !known.is_old)
    }

    fn rests(&self, id: &ConnectionId) -> Rests {
        self.known(id).map_or(Rests::No, |known| known.rests)
    }

    fn is_usable(&self, id: &ConnectionId, now: Instant) -> bool {
        match self.rests(id) {
            Rests::No => true,
            Rests::Until(end) => end <= now,
            Rests::UntilFixed => false,
        }
    }

    pub fn fit(&mut self, was: &Connections, connections: &Connections) {
        let methods = connections.all();
        self.troubles
            .retain(|known| methods.iter().any(|method| method.id == known.method));
        if !connections.tries_others() {
            if was.current().id != connections.current().id {
                self.forget_trouble(&connections.current().id);
            }
            return self.try_all_again();
        }
        if was.current().id != connections.current().id {
            return self.go_back(connections);
        }
        let mut candidates = connections.candidates();
        let instead = self.instead.as_ref();
        if instead.is_some_and(|id| candidates.all(|method| method.id != *id)) {
            self.go_home();
        }
    }

    pub fn go_back(&mut self, connections: &Connections) {
        self.forget_trouble(&connections.current().id);
        self.go_home();
    }

    fn go_home(&mut self) {
        self.instead = None;
        self.is_up = false;
        self.count_again();
    }

    pub fn begin(&mut self, connections: &Connections) {
        self.go_home();
        let mut candidates = connections.candidates();
        let first = candidates.find(|method| self.rests(&method.id) == Rests::No);
        if let Some(first) = first {
            let is_current = first.id == connections.current().id;
            self.instead = (!is_current).then(|| first.id.clone());
        }
    }

    pub fn start_over(&mut self) {
        *self = Self::default();
    }

    pub fn try_all_again(&mut self) {
        let mut troubles = std::mem::take(&mut self.troubles);
        for known in &mut troubles {
            known.rests = Rests::No;
            known.is_old = true;
        }
        *self = Self {
            troubles,
            ..Self::default()
        };
    }

    pub fn note_status(&mut self, status: HostStatus, is_reached: bool, connections: &Connections) {
        if connections.tries_others() {
            return;
        }
        if is_reached {
            let in_use = self.in_use(connections).clone();
            self.forget_trouble(&in_use);
            for known in &mut self.troubles {
                known.is_old = true;
            }
        } else if status.is_trouble() {
            self.note(status, Rests::No, connections);
        }
    }

    pub fn forget_trouble(&mut self, method: &ConnectionId) {
        self.troubles.retain(|known| known.method != *method);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ConnectionKind, ConnectionMethod};

    const OFFLINE: HostStatus = HostStatus::Troubled(HostTrouble::Offline);
    const UNKNOWN: HostStatus = HostStatus::Troubled(HostTrouble::Unknown);
    const LIMIT: HostStatus = HostStatus::Troubled(HostTrouble::RelayBusy);
    const ANOTHER_HOST: HostStatus = HostStatus::Troubled(HostTrouble::DifferentHost);

    const HOME: usize = 0;
    const AWAY: usize = 1;
    const SSH: usize = 2;
    const RELAY: usize = 3;

    struct Bench {
        backup: Backup,
        connections: Connections,
        ids: Vec<ConnectionId>,
        now: Instant,
    }

    #[derive(Debug, PartialEq)]
    struct Then {
        used: usize,
        after: Option<u64>,
    }

    fn stays(used: usize) -> Then {
        Then { used, after: None }
    }

    fn tries(used: usize, after: u64) -> Then {
        let after = Some(after);
        Then { used, after }
    }

    impl Bench {
        fn new() -> Self {
            let kinds = [
                ConnectionKind::Https,
                ConnectionKind::Https,
                ConnectionKind::Ssh,
                ConnectionKind::Relay,
            ];
            let mut methods = kinds.map(|kind| ConnectionMethod::another(kind, None));
            let ids = methods.iter().map(|method| method.id.clone()).collect();
            let mut connections = Connections::only(methods[0].clone());
            for method in &mut methods[1..] {
                connections.add(method.clone());
            }
            connections.try_others(true);
            Self {
                backup: Backup::default(),
                connections,
                ids,
                now: Instant::now(),
            }
        }

        fn over_relay_too() -> Self {
            let mut bench = Self::new();
            bench.connections.try_relay(true);
            bench
        }

        fn used(&self) -> usize {
            let used = self.backup.in_use(&self.connections);
            let mut ids = self.ids.iter();
            ids.position(|id| id == used).expect("用得到的連線方式")
        }

        fn after(&mut self, what: Happened) -> Then {
            let next = self.backup.happened(what, self.now, &self.connections);
            let after = match next {
                Next::Stay => None,
                Next::Try { after } => Some(after.as_secs()),
            };
            let used = self.used();
            Then { used, after }
        }

        fn all(mut self, happened: &[Happened]) -> Self {
            for what in happened {
                self.after(*what);
            }
            self
        }

        fn later(&mut self, seconds: u64) {
            self.now += Duration::from_secs(seconds);
        }

        fn change(&mut self, change: impl FnOnce(&mut Connections, &[ConnectionId])) {
            let was = self.connections.clone();
            change(&mut self.connections, &self.ids);
            self.backup.fit(&was, &self.connections);
        }

        fn pause_of(&self, method: usize) -> Option<Pause> {
            let mut troubles = self.backup.troubles().into_iter();
            troubles
                .find(|trouble| trouble.method == self.ids[method])?
                .pause
        }
    }

    use Happened::{Connected, Dropped, Failed, TookLong};

    const ONCE: &[Happened] = &[Failed(OFFLINE)];
    const TWICE: &[Happened] = &[Failed(OFFLINE), Failed(OFFLINE)];
    const UP: &[Happened] = &[Connected];
    const ON_AWAY: &[Happened] = &[Failed(OFFLINE), Failed(OFFLINE), Connected];
    const AWAY_FAILED_ONCE: &[Happened] = &[Failed(OFFLINE), Failed(OFFLINE), Failed(OFFLINE)];
    const HOME_PAUSED: &[Happened] = &[Failed(ANOTHER_HOST), Connected];
    const AWAY_AND_HOME_PAUSED: &[Happened] =
        &[Failed(ANOTHER_HOST), Failed(ANOTHER_HOST), Connected];

    type Situation = (&'static str, &'static [Happened], [(Happened, Then); 6]);

    #[test]
    fn every_event_in_every_situation() {
        let table: &[Situation] = &[
            (
                "剛開始連",
                &[],
                [
                    (Connected, stays(HOME)),
                    (Dropped, stays(HOME)),
                    (TookLong(UNKNOWN), tries(AWAY, 0)),
                    (Failed(OFFLINE), stays(HOME)),
                    (Failed(LIMIT), tries(AWAY, 0)),
                    (Failed(ANOTHER_HOST), tries(AWAY, 0)),
                ],
            ),
            (
                "連不上一次",
                ONCE,
                [
                    (Connected, stays(HOME)),
                    (Dropped, stays(HOME)),
                    (TookLong(OFFLINE), tries(AWAY, 0)),
                    (Failed(OFFLINE), tries(AWAY, 0)),
                    (Failed(LIMIT), tries(AWAY, 0)),
                    (Failed(ANOTHER_HOST), tries(AWAY, 0)),
                ],
            ),
            (
                "以目前使用的那一種連著",
                UP,
                [
                    (Connected, stays(HOME)),
                    (Dropped, stays(HOME)),
                    (TookLong(UNKNOWN), tries(AWAY, 0)),
                    (Failed(OFFLINE), stays(HOME)),
                    (Failed(LIMIT), tries(AWAY, 0)),
                    (Failed(ANOTHER_HOST), tries(AWAY, 0)),
                ],
            ),
            (
                "正在試下一種",
                TWICE,
                [
                    (Connected, stays(AWAY)),
                    (Dropped, tries(HOME, 0)),
                    (TookLong(UNKNOWN), tries(SSH, 0)),
                    (Failed(OFFLINE), stays(AWAY)),
                    (Failed(LIMIT), tries(SSH, 0)),
                    (Failed(ANOTHER_HOST), tries(SSH, 0)),
                ],
            ),
            (
                "下一種也連不上一次",
                AWAY_FAILED_ONCE,
                [
                    (Connected, stays(AWAY)),
                    (Dropped, tries(HOME, 0)),
                    (TookLong(UNKNOWN), tries(SSH, 0)),
                    (Failed(OFFLINE), tries(SSH, 0)),
                    (Failed(LIMIT), tries(SSH, 0)),
                    (Failed(ANOTHER_HOST), tries(SSH, 0)),
                ],
            ),
            (
                "備援中",
                ON_AWAY,
                [
                    (Connected, stays(AWAY)),
                    (Dropped, tries(HOME, 0)),
                    (TookLong(UNKNOWN), tries(HOME, 0)),
                    (Failed(OFFLINE), tries(HOME, 0)),
                    (Failed(LIMIT), tries(HOME, 0)),
                    (Failed(ANOTHER_HOST), tries(HOME, 0)),
                ],
            ),
            (
                "備援中,目前使用的那一種停用",
                HOME_PAUSED,
                [
                    (Connected, stays(AWAY)),
                    (Dropped, stays(AWAY)),
                    (TookLong(UNKNOWN), tries(SSH, 0)),
                    (Failed(OFFLINE), stays(AWAY)),
                    (Failed(LIMIT), tries(SSH, 0)),
                    (Failed(ANOTHER_HOST), tries(SSH, 0)),
                ],
            ),
            (
                "備援中,前兩種都停用",
                AWAY_AND_HOME_PAUSED,
                [
                    (Connected, stays(SSH)),
                    (Dropped, stays(SSH)),
                    (TookLong(UNKNOWN), stays(SSH)),
                    (Failed(OFFLINE), stays(SSH)),
                    (Failed(LIMIT), stays(SSH)),
                    (Failed(ANOTHER_HOST), stays(SSH)),
                ],
            ),
        ];
        for (situation, before, events) in table {
            for (what, expected) in events {
                let mut bench = Bench::new().all(before);
                assert_eq!(bench.after(*what), *expected, "{situation}:{what:?}");
            }
        }
    }

    #[test]
    fn nothing_is_chosen_while_it_is_turned_off() {
        for before in [&[][..], ONCE, UP] {
            for what in [
                TookLong(UNKNOWN),
                Failed(OFFLINE),
                Failed(LIMIT),
                Failed(ANOTHER_HOST),
                Dropped,
            ] {
                let mut bench = Bench::new();
                bench.connections.try_others(false);
                let mut bench = bench.all(before);
                assert_eq!(bench.after(what), stays(HOME), "{what:?}");
                assert_eq!(bench.backup.troubles(), []);
            }
        }
    }

    #[test]
    fn what_each_trouble_means() {
        use HostTrouble::*;
        let troubled = HostStatus::Troubled;
        let table = [
            (troubled(Offline), stays(HOME), None),
            (troubled(Unreachable), stays(HOME), None),
            (troubled(NotTrusted), stays(HOME), None),
            (troubled(RelayUnreachable), stays(HOME), None),
            (troubled(NotInstalled), stays(HOME), None),
            (troubled(NotRunning), stays(HOME), None),
            (troubled(Unknown), stays(HOME), None),
            (troubled(Ssh(SshTrouble::Unreachable)), stays(HOME), None),
            (troubled(RelayBusy), tries(AWAY, 0), Some(Pause::ForNow)),
            (
                troubled(TooManyDevices),
                tries(AWAY, 0),
                Some(Pause::ForNow),
            ),
            (troubled(Removed), tries(AWAY, 0), Some(Pause::UntilFixed)),
            (
                troubled(DifferentHost),
                tries(AWAY, 0),
                Some(Pause::UntilFixed),
            ),
            (
                troubled(Ssh(SshTrouble::NotInstalled)),
                tries(AWAY, 0),
                Some(Pause::UntilFixed),
            ),
            (
                troubled(Ssh(SshTrouble::PasswordRequired)),
                tries(AWAY, 0),
                Some(Pause::UntilFixed),
            ),
            (
                troubled(Ssh(SshTrouble::KeyRefused)),
                tries(AWAY, 0),
                Some(Pause::UntilFixed),
            ),
            (
                troubled(Ssh(SshTrouble::HostKeyUnknown)),
                tries(AWAY, 0),
                Some(Pause::UntilFixed),
            ),
            (
                troubled(Ssh(SshTrouble::HostKeyChanged)),
                tries(AWAY, 0),
                Some(Pause::UntilFixed),
            ),
            (
                HostStatus::CredentialsMissing,
                tries(AWAY, 0),
                Some(Pause::UntilFixed),
            ),
            (
                HostStatus::CredentialsUnreadable,
                tries(AWAY, 0),
                Some(Pause::ForNow),
            ),
        ];
        for (why, expected, pause) in table {
            let mut bench = Bench::new();
            assert_eq!(bench.after(Failed(why)), expected, "{why:?}");
            assert_eq!(bench.pause_of(HOME), pause, "{why:?}");
            assert_eq!(bench.backup.troubles()[0].why, why);
        }
        for of_the_host in [Busy, TooOld, HerdrMissing, HerdrStopped, HerdrFailed] {
            let mut bench = Bench::new();
            for _ in 0..3 {
                let then = bench.after(Failed(troubled(of_the_host)));
                assert_eq!(then, stays(HOME), "{of_the_host:?}");
            }
            assert_eq!(bench.backup.troubles(), []);
        }
    }

    #[test]
    fn a_connection_in_between_starts_the_count_again() {
        let mut bench = Bench::new().all(&[Failed(OFFLINE), Connected, Dropped]);
        assert_eq!(bench.after(Failed(OFFLINE)), stays(HOME));
        assert_eq!(bench.after(Failed(OFFLINE)), tries(AWAY, 0));
    }

    #[test]
    fn the_relay_is_only_tried_when_agreed_or_chosen() {
        let round = |mut bench: Bench| {
            let mut used = vec![bench.used()];
            for _ in 0..3 {
                used.push(bench.after(TookLong(UNKNOWN)).used);
            }
            used
        };
        assert_eq!(round(Bench::new()), [HOME, AWAY, SSH, HOME]);
        assert_eq!(round(Bench::over_relay_too()), [HOME, AWAY, SSH, RELAY]);
        let mut chosen = Bench::new();
        chosen.change(|connections, ids| {
            connections.choose(&ids[RELAY]);
        });
        assert_eq!(round(chosen), [RELAY, HOME, AWAY, SSH]);
    }

    #[test]
    fn the_order_decides_what_comes_after_the_current_one() {
        let mut bench = Bench::new();
        bench.change(|connections, ids| {
            connections.choose(&ids[AWAY]);
            connections.put(&ids[SSH], 0);
        });
        let used = [(); 3].map(|()| bench.after(TookLong(UNKNOWN)).used);
        assert_eq!(used, [SSH, HOME, AWAY]);
    }

    #[test]
    fn rounds_that_fail_come_further_and_further_apart() {
        let mut bench = Bench::new();
        let mut round = || {
            let first = bench.after(TookLong(UNKNOWN));
            let second = bench.after(TookLong(UNKNOWN));
            assert_eq!([first, second], [tries(AWAY, 0), tries(SSH, 0)]);
            let last = bench.after(TookLong(UNKNOWN));
            assert_eq!(last.used, HOME);
            last.after
        };
        let pauses = [(); 6].map(|()| round());
        assert_eq!(pauses, [5, 10, 20, 40, 60, 60].map(Some));
        bench.after(Connected);
        let mut round = || {
            bench.after(TookLong(UNKNOWN));
            bench.after(TookLong(UNKNOWN));
            bench.after(TookLong(UNKNOWN)).after
        };
        assert_eq!(round(), Some(5));
    }

    #[test]
    fn a_limit_ends_by_itself_and_the_rest_waits_for_the_user() {
        let mut bench = Bench::new();
        bench.after(Failed(LIMIT));
        bench.after(Connected);
        assert_eq!(bench.after(Dropped), stays(AWAY));
        bench.later(5 * 60);
        assert_eq!(bench.after(Dropped), tries(HOME, 0));

        let mut bench = Bench::new().all(HOME_PAUSED);
        bench.later(24 * 60 * 60);
        assert_eq!(bench.after(Dropped), stays(AWAY));
        let home = bench.ids[HOME].clone();
        bench.backup.forget_trouble(&home);
        assert_eq!(bench.after(Dropped), tries(HOME, 0));
    }

    #[test]
    fn when_only_a_limited_one_is_left_it_is_waited_for() {
        let mut bench = Bench::new();
        assert_eq!(bench.after(Failed(LIMIT)), tries(AWAY, 0));
        bench.later(60);
        assert_eq!(bench.after(Failed(ANOTHER_HOST)), tries(SSH, 0));
        assert_eq!(bench.after(Failed(ANOTHER_HOST)), tries(HOME, 240));
    }

    #[test]
    fn going_back_tries_the_current_one_even_if_it_was_paused() {
        let mut bench = Bench::new().all(AWAY_AND_HOME_PAUSED);
        bench.backup.go_back(&bench.connections);
        assert_eq!(bench.used(), HOME);
        assert_eq!(bench.pause_of(HOME), None);
        assert_eq!(bench.pause_of(AWAY), Some(Pause::UntilFixed));
        assert_eq!(bench.after(Failed(OFFLINE)), stays(HOME));
        assert_eq!(bench.after(Failed(OFFLINE)), tries(SSH, 0));
    }

    #[test]
    fn beginning_again_leaves_out_what_is_paused() {
        let mut bench = Bench::new().all(HOME_PAUSED);
        bench.after(TookLong(UNKNOWN));
        bench.backup.begin(&bench.connections);
        assert_eq!(bench.used(), AWAY);
        assert_eq!(bench.pause_of(HOME), Some(Pause::UntilFixed));
    }

    #[test]
    fn changes_the_user_makes_decide_what_is_used() {
        type Change = fn(&mut Connections, &[ConnectionId]) -> bool;
        let table: &[(&str, Change, usize)] = &[
            ("關掉開關", |now, _| now.try_others(false), HOME),
            ("不再用中繼", |now, _| now.try_relay(false), HOME),
            ("移除正在用的", |now, ids| now.remove(&ids[RELAY]), HOME),
            ("移除沒在用的", |now, ids| now.remove(&ids[SSH]), RELAY),
            ("移除目前使用的", |now, ids| now.remove(&ids[HOME]), AWAY),
            ("排順序", |now, ids| now.put(&ids[RELAY], 0), RELAY),
            ("選另一種", |now, ids| now.choose(&ids[SSH]), SSH),
            ("選正在用的", |now, ids| now.choose(&ids[RELAY]), RELAY),
        ];
        for (name, change, used) in table {
            let mut bench = Bench::over_relay_too();
            for _ in 0..3 {
                bench.after(TookLong(UNKNOWN));
            }
            bench.after(Connected);
            assert_eq!(bench.used(), RELAY);
            bench.change(|now, ids| assert!(change(now, ids)));
            assert_eq!(bench.used(), *used, "{name}");
            let is_current = bench.connections.current().id == bench.ids[*used];
            assert_eq!(bench.backup.is_instead(), !is_current, "{name}");
        }
    }

    #[test]
    fn choosing_a_paused_one_uses_it_again() {
        let mut bench = Bench::new().all(AWAY_AND_HOME_PAUSED);
        bench.change(|connections, ids| {
            connections.choose(&ids[AWAY]);
        });
        assert_eq!(bench.used(), AWAY);
        assert_eq!(bench.pause_of(AWAY), None);
        assert_eq!(bench.pause_of(HOME), Some(Pause::UntilFixed));
    }
}
