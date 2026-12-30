use std::mem;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use jiff::Timestamp;
use purrdr_relay_client::{
    Chat, Connection, Delivery, Error, ForceStopOutcome, HostRelay, NewTab, OutgoingMessage,
    PlanUsage, StopReport,
};
use tokio::sync::{mpsc, watch};
use tokio::time::{sleep, timeout};

use crate::absences::ToCount;
use crate::adding::{KnownMethod, ToAdd};
use crate::cause::Cause;
use crate::chat_view::Reloads;
use crate::connection_test::ToTest;
use crate::connections::SignInKey;
use crate::editing::ToEdit;
use crate::folder_picker::{Listed, ToList};
use crate::host_setup::ToRemoveService;
use crate::launch_choices::{ChoicesRead, ToReadChoices};
use crate::mode_check::{ModeRead, ToReadMode};
use crate::new_chat::{Looked, Started, ToLook, ToStart};
use crate::new_devices::{DeviceAnswered, NewDeviceWait, ToAnswerDevice};
use crate::notes::{NoteHandled, NoteRead, ToHandleNote, ToReadNote};
use crate::past_sessions::{SessionsRead, ToReadSessions};
use crate::plan_usage::ToReadUsage;
use crate::relay_setup::{ReadyRelay, ToSetUp};
use crate::relay_upkeep::ToTend;
use crate::relays::ToLookAtRelay;
use crate::reminders::ToRemind;
use crate::requests::{Answered, RequestNews, ToAnswer};
use crate::secrets::Asking;
use crate::services::{Clock, Event, Reporter};
use crate::tab_changes::{TabChanged, ToChangeTab};
use crate::tailscale::{Over, SignInsAsked, TailscaleSignInKey, listen};
use crate::terminal_session::Attachment;
use crate::upkeep::{Duty, Tended, ToWait};
use crate::watch::{Finishing, ToWatch};
use crate::worktrees::{ProjectSeen, ToCreateWorktree, ToLookAtProject, WorktreeCreated};
use crate::{ChatKey, CheckFailure, HostId, OutgoingId, Services, Typed, UsageAgent};

const LONGEST_CHECK: Duration = Duration::from_secs(30);
pub(crate) const DAY: Duration = Duration::from_hours(24);
const BETWEEN_LOOKS: Duration = Duration::from_mins(1);
const UNNOTICED: Duration = Duration::from_secs(1);
const READS_NOTES_EVERY: Duration = Duration::from_secs(10);
const STOPS_WITHIN: Duration = Duration::from_secs(10);
const LONGEST_MESSAGE_WAIT: Duration = Duration::from_secs(3);

#[must_use]
pub(crate) enum Work {
    Watch(ToWatch, Held),
    Errand(Box<HostErrand>, Held),
    Remove(SignInKey),
    Add(ToAdd, Vec<KnownMethod>),
    Edit(ToEdit),
    Test(ToTest, Held),
    LookForThisComputer,
    CheckVersion(Held),
    WaitADay(Held),
    Terminal(Attachment),
    Later(Duration, RequestNews),
    CountAbsence(ToCount, Held),
    CountWait(ToRemind, Held),
    WaitForMessage(u64),
    WaitForNewChat(u64, Duration),
    LookAgain(Duration),
    ReloadTakesLong(Reloads, u64),
    WaitToStop(ChatKey, u64),
    WaitForNotes,
    WaitForUpkeep(ToWait),
    WaitForNewDevice(NewDeviceWait, Duration),
    RemoveHostService(ToRemoveService),
    ListenForSignIns(SignInsAsked),
    WaitForSignIn(TailscaleSignInKey, Over, Held),
    SetUpRelay(ToSetUp, Held),
    KeepRelayToken(u64, Box<ReadyRelay>, Typed),
    DeleteRelayToken(String, String),
    CheckRelayToken(String),
    LookAtRelay(ToLookAtRelay),
    TendRelay(ToTend),
    FindRelay(SignInKey),
    WaitForRelays(Timestamp, Held),
    WaitForRelayOnHost(u64, Duration),
    WaitForTraffic(Duration),
}

pub(crate) struct HostErrand {
    pub host: HostId,
    pub batch: u64,
    pub connection: Arc<Connection>,
    pub errand: Errand,
}

pub(crate) enum Errand {
    Send(ChatKey, OutgoingId, OutgoingMessage),
    Stop(ChatKey, Chat),
    ForceQuit(ChatKey, Chat),
    ReadNote(ToReadNote),
    HandleNote(ToHandleNote),
    UndoNotes(HostId),
    Answer(ToAnswer),
    LookForNewChat(ToLook),
    ListFolders(ToList),
    ReadChoices(ToReadChoices),
    ReadSessions(ToReadSessions),
    ReadMode(ToReadMode),
    StartChat(HostId, Box<ToStart>),
    Discard(HostId, NewTab),
    ChangeTab(ToChangeTab),
    Tend(HostId, Duty),
    AnswerNewDevice(ToAnswerDevice),
    CreateWorktree(ToCreateWorktree),
    LookAtProject(ToLookAtProject),
    ReadUsage(ToReadUsage),
    ReadHostRelay(HostId, u64),
    ReadRelayQuota(HostId),
}

pub(crate) enum Done {
    Sent(ChatKey, OutgoingId, Result<Delivery, Cause>),
    Stopped(ChatKey, Result<StopReport, Cause>),
    Forced(ChatKey, Result<ForceStopOutcome, Cause>),
    NoteRead(NoteRead),
    NoteHandled(NoteHandled),
    NotesUndone(HostId, Result<(), Cause>),
    Answered(Answered),
    LookedForNewChat(Looked),
    FoldersListed(Listed),
    ChoicesRead(ChoicesRead),
    SessionsRead(SessionsRead),
    ModeRead(ModeRead),
    ChatStarted(HostId, Box<Started>),
    NotDiscarded(HostId, NewTab),
    TabChanged(TabChanged),
    Tended(HostId, Tended),
    NewDeviceAnswered(DeviceAnswered),
    WorktreeCreated(WorktreeCreated),
    ProjectSeen(ProjectSeen),
    UsageRead(HostId, UsageAgent, Result<PlanUsage, Error>),
    HostRelayRead(HostId, u64, Result<HostRelay, Error>),
    RelayQuotaRead(HostId, Result<HostRelay, Error>),
    Discarded,
}

pub(crate) struct Hold(watch::Sender<()>);

pub(crate) struct Held(watch::Receiver<()>);

pub(crate) struct Runner {
    services: Services,
    reporter: Reporter,
    under_way: (mpsc::Sender<()>, mpsc::Receiver<()>),
}

impl Runner {
    pub fn new(services: Services, reporter: Reporter) -> Self {
        Self {
            services,
            reporter,
            under_way: mpsc::channel(1),
        }
    }

    pub fn changes_end(&mut self) -> impl Future<Output = ()> + use<> {
        let (under_way, mut ended) = mem::replace(&mut self.under_way, mpsc::channel(1));
        drop(under_way);
        async move {
            ended.recv().await;
        }
    }

    pub fn now(&self) -> SystemTime {
        (self.services.clock)()
    }

    pub fn start(&self, work: impl Into<Option<Work>>) {
        let Some(work) = work.into() else {
            return;
        };
        let reach = self.services.reach.clone();
        let reporter = self.reporter.clone();
        match work {
            Work::Watch(to_watch, held) => {
                let finishing = Finishing(self.under_way.0.downgrade());
                self.spawn(held.run(reach.watch(to_watch, finishing, reporter)));
            }
            Work::Errand(errand, held) => {
                let under_way = errand
                    .errand
                    .leaves_something()
                    .then(|| self.under_way.0.clone());
                self.spawn(async move {
                    held.run(errand.run(reporter)).await;
                    drop(under_way);
                });
            }
            Work::Remove(key) => self.spawn(reach.remove(key, reporter)),
            Work::Add(to_add, known) => {
                let under_way = self.under_way.0.clone();
                self.spawn(async move {
                    reach.add(to_add, known, reporter).await;
                    drop(under_way);
                });
            }
            Work::Edit(to_edit) => {
                let under_way = self.under_way.0.clone();
                self.spawn(async move {
                    reach.edit(to_edit, reporter).await;
                    drop(under_way);
                });
            }
            Work::Test(to_test, held) => {
                let finishing = Finishing(self.under_way.0.downgrade());
                self.spawn(held.run(reach.test(to_test, finishing, reporter)));
            }
            Work::LookForThisComputer => self.spawn(reach.look_for_this_computer(reporter)),
            Work::CheckVersion(held) => {
                let to_check = self.services.to_check();
                self.spawn(held.run(async move {
                    let checked = timeout(LONGEST_CHECK, to_check.run()).await;
                    let checked = checked.unwrap_or(Err(CheckFailure::Unreachable));
                    reporter.report(Event::VersionChecked(checked));
                }));
            }
            Work::WaitADay(held) => {
                let clock = self.services.clock.clone();
                self.spawn(held.run(async move {
                    a_day_passes(&clock).await;
                    reporter.report(Event::DayPassed);
                }));
            }
            Work::Terminal(attachment) => self.spawn(attachment.run(reporter)),
            Work::Later(after, news) => self.spawn(async move {
                sleep(after).await;
                reporter.report(Event::Request(news));
            }),
            Work::WaitForMessage(number) => self.spawn(async move {
                sleep(LONGEST_MESSAGE_WAIT).await;
                reporter.report(Event::MessageIsLate(number));
            }),
            Work::WaitForNewChat(ticket, time) => self.spawn(async move {
                sleep(time).await;
                reporter.report(Event::NewChatWaited(ticket));
            }),
            Work::LookAgain(after) => self.spawn(async move {
                sleep(after).await;
                reporter.report(Event::LookAgain);
            }),
            Work::WaitToStop(chat, wait) => self.spawn(async move {
                sleep(STOPS_WITHIN).await;
                reporter.report(Event::WaitedToStop(chat, wait));
            }),
            Work::WaitForNotes => self.spawn(async move {
                sleep(READS_NOTES_EVERY).await;
                reporter.report(Event::NotesAreDue);
            }),
            Work::ReloadTakesLong(what, number) => self.spawn(async move {
                sleep(UNNOTICED).await;
                reporter.report(Event::ReloadTakesLong(what, number));
            }),
            Work::WaitForUpkeep(to_wait) => self.spawn(async move {
                sleep(to_wait.time).await;
                reporter.report(Event::UpkeepWaited(to_wait.host, to_wait.ticket));
            }),
            Work::WaitForNewDevice(wait, time) => self.spawn(async move {
                sleep(time).await;
                reporter.report(Event::NewDeviceWaited(wait));
            }),
            Work::ListenForSignIns(asked) => {
                self.spawn(listen(asked, reach.signing_in, reporter));
            }
            Work::WaitForSignIn(key, over, held) => self.spawn(async move {
                held.run(over).await;
                reporter.report(Event::SignInOver(key));
            }),
            Work::RemoveHostService(to_remove) => {
                let under_way = self.under_way.0.clone();
                let host = to_remove.key.host.clone();
                self.spawn(async move {
                    let removed = reach.remove_host_service(to_remove).await;
                    reporter.report(Event::HostServiceRemoved(host, removed));
                    drop(under_way);
                });
            }
            Work::SetUpRelay(to_set_up, held) => {
                let door = self.services.cloudflare.clone();
                self.spawn(held.run(to_set_up.run(door, reporter)));
            }
            Work::KeepRelayToken(number, ready, token) => {
                let under_way = self.under_way.0.clone();
                self.spawn(async move {
                    let kept = reach.keep_relay_token(&ready.account.id, &token).await;
                    reporter.report(Event::RelayTokenKept(number, ready, kept));
                    drop(under_way);
                });
            }
            Work::DeleteRelayToken(address, account) => self.spawn(async move {
                let deleted = reach.delete_relay_token(&account).await;
                reporter.report(Event::RelayTokenDeleted(address, deleted));
            }),
            Work::CheckRelayToken(account) => {
                let door = self.services.cloudflare.clone();
                self.spawn(async move {
                    let token = match reach.relay_token(&account, Asking::Never).await {
                        Ok(Some(token)) => token,
                        Ok(None) => return reporter.report(Event::RelayTokenGone(account)),
                        Err(_) => return,
                    };
                    let checked = match door.with_token(token.text()) {
                        Ok(cloudflare) => cloudflare.check_token().await,
                        Err(error) => Err(error),
                    };
                    reporter.report(Event::RelayTokenChecked(account, checked));
                });
            }
            Work::TendRelay(to_tend) => {
                let door = self.services.cloudflare.clone();
                let under_way = self.under_way.0.clone();
                self.spawn(async move {
                    to_tend.run(reach, door, reporter).await;
                    drop(under_way);
                });
            }
            Work::LookAtRelay(look) => {
                let version = self.services.cloudflare.relay_version(&look.address);
                self.spawn(async move {
                    reporter.report(Event::RelayLookedAt(look.address, version.await));
                });
            }
            Work::FindRelay(key) => self.spawn(reach.find_relay(key, reporter)),
            Work::WaitForRelays(until, held) => {
                let clock = self.services.clock.clone();
                self.spawn(held.run(async move {
                    comes(until, &clock).await;
                    reporter.report(Event::RelaysAreDue);
                }));
            }
            Work::WaitForTraffic(time) => self.spawn(async move {
                sleep(time).await;
                reporter.report(Event::TrafficIsDue);
            }),
            Work::WaitForRelayOnHost(number, time) => self.spawn(async move {
                sleep(time).await;
                reporter.report(Event::WaitedForRelayOnHost(number));
            }),
            Work::CountAbsence(to_count, held) => {
                let clock = self.services.clock.clone();
                self.spawn(held.run(to_count.run(clock, reporter)));
            }
            Work::CountWait(to_remind, held) => {
                let clock = self.services.clock.clone();
                self.spawn(held.run(to_remind.run(clock, reporter)));
            }
        }
    }

    fn spawn(&self, work: impl Future<Output = ()> + Send + 'static) {
        self.services.handle.spawn(work);
    }
}

async fn comes(until: Timestamp, clock: &Clock) {
    loop {
        let now = Timestamp::try_from(clock()).unwrap_or(Timestamp::MAX);
        let left = until.duration_since(now);
        if !left.is_positive() {
            return;
        }
        sleep(left.unsigned_abs().min(BETWEEN_LOOKS)).await;
    }
}

async fn a_day_passes(clock: &Clock) {
    let mut passed = Duration::ZERO;
    while passed < DAY {
        let start = clock();
        sleep(BETWEEN_LOOKS).await;
        let by_clock = clock().duration_since(start).unwrap_or_default();
        passed += by_clock.max(BETWEEN_LOOKS);
    }
}

impl HostErrand {
    async fn run(self, reporter: Reporter) {
        let done = self.errand.run(self.connection).await;
        reporter.report(Event::Finished(self.host, self.batch, done));
    }
}

impl Errand {
    fn leaves_something(&self) -> bool {
        match self {
            Self::StartChat(..)
            | Self::Discard(..)
            | Self::AnswerNewDevice(_)
            | Self::CreateWorktree(_) => true,
            Self::ChangeTab(change) => change.leaves_something(),
            Self::Tend(_, duty) => duty.leaves_something(),
            _ => false,
        }
    }

    async fn run(self, connection: Arc<Connection>) -> Done {
        match self {
            Self::Send(chat, id, message) => {
                let result = connection.send(&message).await.map_err(Cause::from);
                Done::Sent(chat, id, result)
            }
            Self::Stop(chat, known) => {
                let result = connection.stop(&known).await.map_err(Cause::from);
                Done::Stopped(chat, result)
            }
            Self::ForceQuit(chat, known) => {
                let result = connection.force_stop(&known).await.map_err(Cause::from);
                Done::Forced(chat, result)
            }
            Self::ReadNote(read) => Done::NoteRead(read.run(&connection).await),
            Self::HandleNote(handle) => Done::NoteHandled(handle.run(&connection).await),
            Self::UndoNotes(host) => {
                let result = connection.restore_notes().await;
                Done::NotesUndone(host, result.map(drop).map_err(Cause::from))
            }
            Self::Answer(answer) => Done::Answered(answer.send(&connection).await),
            Self::LookForNewChat(look) => Done::LookedForNewChat(look.run(&connection).await),
            Self::ChangeTab(change) => Done::TabChanged(change.run(&connection).await),
            Self::Tend(host, duty) => Done::Tended(host, duty.run(&connection).await),
            Self::AnswerNewDevice(answer) => {
                Done::NewDeviceAnswered(answer.send(&connection).await)
            }
            Self::CreateWorktree(create) => Done::WorktreeCreated(create.run(&connection).await),
            Self::ReadUsage(ToReadUsage { host, agent, anew }) => {
                let read = match anew {
                    true => connection.refresh_plan_usage(&agent.kind()).await,
                    false => connection.plan_usage(&agent.kind()).await,
                };
                Done::UsageRead(host, agent, read)
            }
            Self::ReadHostRelay(host, number) => {
                Done::HostRelayRead(host, number, connection.relay().await)
            }
            Self::ReadRelayQuota(host) => Done::RelayQuotaRead(host, connection.relay().await),
            Self::LookAtProject(look) => Done::ProjectSeen(look.run(&connection).await),
            Self::ListFolders(list) => Done::FoldersListed(list.run(&connection).await),
            Self::ReadChoices(read) => Done::ChoicesRead(read.run(&connection).await),
            Self::ReadSessions(read) => Done::SessionsRead(read.run(&connection).await),
            Self::ReadMode(read) => Done::ModeRead(read.run(&connection).await),
            Self::StartChat(host, start) => {
                Done::ChatStarted(host, Box::new(start.run(&connection).await))
            }
            Self::Discard(host, tab) => match connection.discard(&tab).await {
                Ok(_) => Done::Discarded,
                Err(_) => Done::NotDiscarded(host, tab),
            },
        }
    }
}

impl Hold {
    pub fn new() -> Self {
        Self(watch::Sender::new(()))
    }

    pub fn held(&self) -> Held {
        Held(self.0.subscribe())
    }
}

impl Held {
    async fn run(mut self, work: impl Future<Output = ()>) {
        tokio::select! {
            biased;
            _ = self.0.changed() => {}
            () = work => {}
        }
    }

    #[cfg(test)]
    pub fn is_let_go(&self) -> bool {
        self.0.has_changed().is_err()
    }
}
