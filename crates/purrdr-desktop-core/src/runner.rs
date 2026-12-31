use std::mem;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use jiff::Timestamp;
use purrdr_relay_client::{
    self as relay, Chat, Connection, Delivery, Error, ForceStopOutcome, HostRelay, NewTab,
    OtherChat, OtherStopReport, OutgoingMessage, PaneId, PlanUsage, SshDestination, StatusBar,
    StopReport,
};
use tokio::sync::{mpsc, watch};
use tokio::task::spawn_blocking;
use tokio::time::{sleep, timeout};

use crate::absences::ToCount;
use crate::adding::{KnownMethod, ToAdd};
use crate::agent_settings::{
    ModelsRead, SettingsRead, Switched, ToReadModels, ToReadSettings, ToSwitch,
};
use crate::attachments::{self, ToRead, ToUpload, UploadTrouble};
use crate::background::{AgentsRead, AgentsStopped, ToFollowWorkflow, ToReadAgents, ToStopAgents};
use crate::cause::Cause;
use crate::changes::{ChangesRead, ToReadChanges};
use crate::chat_usage::{ContextRead, ToReadContext};
use crate::chat_view::Reloads;
use crate::connection_test::ToTest;
use crate::connections::SignInKey;
use crate::diagnostic_log::DiagnosticLog;
use crate::editing::ToEdit;
use crate::files_windows::{FilesDone, FilesDuty};
use crate::folder_picker::{Listed, ToList};
use crate::host_files::{FileRead, ToReadFile};
use crate::host_keys::SshInUse;
use crate::host_setup::ToRemoveService;
use crate::launch_choices::{ChoicesRead, ToReadChoices};
use crate::new_chat::{Looked, Started, ToLook, ToStart};
use crate::new_devices::{DeviceAnswered, NewDeviceWait, ToAnswerDevice};
use crate::new_in_source::{MadeInSource, SourceTold, ToAskSource, ToMake};
use crate::notes::{NoteHandled, NoteRead, ToHandleNote, ToReadNote};
use crate::outbox::LONGEST_IN_LINE;
use crate::pages::ToReadPage;
use crate::past_sessions::{SessionsRead, ToReadSessions};
use crate::plan_usage::ToReadUsage;
use crate::relay_access::{ToChangeRelay, ToJoinRelay};
use crate::relay_setup::{ReadyRelay, ToSetUp};
use crate::relay_upkeep::ToTend;
use crate::relays::ToLookAtRelay;
use crate::reminders::ToRemind;
use crate::requests::{Answered, RequestNews, ToAnswer};
use crate::review::{ReviewChecked, ToCheckReview};
use crate::secrets::Asking;
use crate::services::{Clock, Event, Removing, Reporter};
use crate::shells::{ShellDone, ShellDuty};
use crate::slash_menu::{CommandsRead, ToReadCommands};
use crate::tab_changes::{TabChanged, ToChangeTab};
use crate::tailscale::{Over, SignInsAsked, TailscaleSignInKey, listen};
use crate::terminal_session::Attachment;
use crate::text_editor::{EditorDone, EditorDuty};
use crate::tools_here::{ToLookAtTools, ToolsSeen};
use crate::transfers::ToTransfer;
use crate::upkeep::{Duty, Tended, ToWait};
use crate::watch::{Finishing, ToWatch};
use crate::worktrees::{ProjectSeen, ToCreateWorktree, ToLookAtProject, WorktreeCreated};
use crate::{
    ChatKey, CheckFailure, EditorId, HostId, OutgoingId, Services, Typed, UsageAgent, Viewer,
};

const LONGEST_CHECK: Duration = Duration::from_secs(30);
pub(crate) const DAY: Duration = Duration::from_hours(24);
const BETWEEN_LOOKS: Duration = Duration::from_mins(1);
const UNNOTICED: Duration = Duration::from_secs(1);
const A_SECOND: Duration = Duration::from_secs(1);
const READS_NOTES_EVERY: Duration = Duration::from_secs(10);
const READS_STATUS_BAR_EVERY: Duration = Duration::from_secs(1);
const STOPS_WITHIN: Duration = Duration::from_secs(10);
const KEEPS_OFFLINE_EVERY: Duration = Duration::from_secs(5);
const TELLS_CAUGHT_UP_FOR: Duration = Duration::from_secs(3);
const LONGEST_MESSAGE_WAIT: Duration = Duration::from_secs(3);

#[must_use]
pub(crate) enum Work {
    Watch(ToWatch, Held),
    Errand(Box<HostErrand>, Held),
    Remove(SignInKey, Removing),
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
    WaitForSettings(u64, Duration),
    WaitForCommands(u64, Duration),
    WaitASecond,
    ReadFile(ChatKey, ToRead),
    WaitForTools(u64, Duration),
    LookAgain(Duration),
    ReloadTakesLong(Reloads, u64),
    WaitToStop(ChatKey, u64),
    WaitForNotes,
    WaitToKeepOffline,
    WaitInLine(HostId),
    TellCaughtUp(Viewer, u64),
    ExportLog(DiagnosticLog, PathBuf),
    WaitForUpkeep(ToWait),
    WaitForNewDevice(NewDeviceWait, Duration),
    RemoveHostService(ToRemoveService),
    Transfer(ToTransfer, Held),
    WaitForStatusBar(u64),
    ReadPage(ToReadPage, Held),
    FollowWorkflow(ToFollowWorkflow, Held),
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
    JoinRelay(Box<ToJoinRelay>),
    ChangeRelay(Box<ToChangeRelay>),
    Forget(SignInKey),
    ForgetHostKey(SignInKey, SshDestination),
    WaitForTraffic(Duration),
    WaitForUsage(Timestamp, Held),
}

pub(crate) struct HostErrand {
    pub host: HostId,
    pub batch: u64,
    pub connection: Arc<Connection>,
    pub errand: Errand,
}

pub(crate) enum Errand {
    Send(ChatKey, OutgoingId, OutgoingMessage),
    Upload(ChatKey, ToUpload),
    Stop(ChatKey, Chat),
    StopElsewhere(ChatKey, Box<OtherChat>),
    ForceQuit(ChatKey, Chat),
    ReadNote(ToReadNote),
    ReadChanges(ToReadChanges),
    CheckReview(ToCheckReview),
    ReadAgents(ToReadAgents),
    StopAgents(ToStopAgents),
    HandleNote(ToHandleNote),
    UndoNotes(HostId),
    Answer(ToAnswer),
    LookForNewChat(ToLook),
    ListFolders(ToList),
    ReadChoices(ToReadChoices),
    ReadSessions(ToReadSessions),
    ReadSettings(Box<ToReadSettings>),
    ReadModels(HostId, ToReadModels),
    ReadCommands(Box<ToReadCommands>),
    Switch(Box<ToSwitch>),
    StartChat(HostId, Box<ToStart>),
    Discard(HostId, NewTab),
    ChangeTab(ToChangeTab),
    Tend(HostId, Duty),
    AnswerNewDevice(ToAnswerDevice),
    CreateWorktree(ToCreateWorktree),
    LookAtProject(ToLookAtProject),
    Files(HostId, FilesDuty),
    EditText(EditorId, EditorDuty),
    Shell(HostId, ShellDuty),
    ReadStatusBar(u64, PaneId),
    ReadFile(ToReadFile),
    ReadUsage(ToReadUsage),
    ReadContext(Box<ToReadContext>),
    ReadOtherUsage(ChatKey, Box<OtherChat>, bool),
    ReadHostRelay(u64),
    ReadRelayQuota(HostId),
    LookAtTools(ToLookAtTools),
    AskSource(ToAskSource),
    MakeInSource(Box<ToMake>),
}

pub(crate) enum Done {
    Sent(ChatKey, OutgoingId, Result<Delivery, Cause>),
    Uploaded(ChatKey, u64, Result<relay::Attachment, UploadTrouble>),
    Stopped(ChatKey, Result<StopReport, Cause>),
    StoppedElsewhere(ChatKey, Result<OtherStopReport, Cause>),
    Forced(ChatKey, Result<ForceStopOutcome, Cause>),
    NoteRead(NoteRead),
    ChangesRead(ChangesRead),
    ReviewChecked(ReviewChecked),
    AgentsRead(AgentsRead),
    AgentsStopped(AgentsStopped),
    NoteHandled(NoteHandled),
    NotesUndone(HostId, Result<(), Cause>),
    Answered(Answered),
    LookedForNewChat(Looked),
    FoldersListed(Listed),
    ChoicesRead(ChoicesRead),
    SessionsRead(SessionsRead),
    SettingsRead(Box<SettingsRead>),
    ModelsRead(HostId, ModelsRead),
    CommandsRead(CommandsRead),
    Switched(Box<Switched>),
    ChatStarted(HostId, Box<Started>),
    NotDiscarded(HostId, NewTab),
    TabChanged(TabChanged),
    Tended(HostId, Tended),
    NewDeviceAnswered(DeviceAnswered),
    WorktreeCreated(WorktreeCreated),
    ProjectSeen(ProjectSeen),
    Files(HostId, FilesDone),
    TextEdited(EditorId, EditorDone),
    Shell(HostId, ShellDone),
    StatusBarRead(u64, Option<StatusBar>),
    FileRead(FileRead),
    UsageRead(HostId, UsageAgent, Result<PlanUsage, Error>),
    OtherUsageRead(ChatKey, Result<PlanUsage, Error>),
    ContextRead(ContextRead),
    HostRelayRead(u64, Result<HostRelay, Error>),
    RelayQuotaRead(HostId, Result<HostRelay, Error>),
    ToolsSeen(ToolsSeen),
    SourceTold(Box<SourceTold>),
    MadeInSource(MadeInSource),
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
            Work::Remove(key, what) => {
                let under_way = self.under_way.0.clone();
                self.spawn(async move {
                    reach.remove(key, what, reporter).await;
                    drop(under_way);
                });
            }
            Work::ForgetHostKey(key, left) => {
                let under_way = self.under_way.0.clone();
                self.spawn(async move {
                    reach.host_keys.leaves(&key, [left]);
                    reach.forget_host_keys(&reporter).await;
                    drop(under_way);
                });
            }
            Work::Forget(key) => {
                let under_way = self.under_way.0.clone();
                self.spawn(async move {
                    reach.forget(key).await;
                    drop(under_way);
                });
            }
            Work::JoinRelay(to_join) => {
                let under_way = self.under_way.0.clone();
                self.spawn(reach.join_relay(*to_join, under_way, reporter));
            }
            Work::ChangeRelay(to_change) => {
                let under_way = self.under_way.0.clone();
                self.spawn(reach.change_relay(*to_change, under_way, reporter));
            }
            Work::Add(to_add, known) => {
                let under_way = self.under_way.0.clone();
                let signing_in = reach.host_keys.signs_in_at(to_add.over_ssh());
                self.spawn(async move {
                    reach.clone().add(to_add, known, reporter.clone()).await;
                    drop(signing_in);
                    reach.forget_host_keys(&reporter).await;
                    drop(under_way);
                });
            }
            Work::Edit(to_edit) => {
                let under_way = self.under_way.0.clone();
                let signing_in = reach.host_keys.signs_in_at(to_edit.over_ssh());
                self.spawn(async move {
                    reach.clone().edit(to_edit, reporter.clone()).await;
                    drop(signing_in);
                    reach.forget_host_keys(&reporter).await;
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
            Work::WaitForSettings(ticket, time) => self.spawn(async move {
                sleep(time).await;
                reporter.report(Event::SettingsWaited(ticket));
            }),
            Work::WaitForCommands(ticket, time) => self.spawn(async move {
                sleep(time).await;
                reporter.report(Event::CommandsWaited(ticket));
            }),
            Work::ReadFile(chat, ToRead { id, path, held }) => {
                self.spawn(held.run(async move {
                    let unreadable = attachments::unreadable(&path);
                    let read = spawn_blocking(move || attachments::read(&path)).await;
                    let read = read.unwrap_or(Err(unreadable));
                    reporter.report(Event::FileWasRead(chat, id, read));
                }));
            }
            Work::WaitASecond => self.spawn(async move {
                sleep(A_SECOND).await;
                reporter.report(Event::SecondPassed);
            }),
            Work::WaitForTools(ticket, time) => self.spawn(async move {
                sleep(time).await;
                reporter.report(Event::ToolsWaited(ticket));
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
            Work::WaitInLine(host) => self.spawn(async move {
                sleep(LONGEST_IN_LINE.unsigned_abs()).await;
                reporter.report(Event::WaitedInLine(host));
            }),
            Work::WaitToKeepOffline => self.spawn(async move {
                sleep(KEEPS_OFFLINE_EVERY).await;
                reporter.report(Event::KeepsOfflineNow);
            }),
            Work::ExportLog(log, file) => self.spawn(async move {
                let saving = file.clone();
                let saved = spawn_blocking(move || log.save_to(&saving)).await;
                reporter.report(Event::LogExported(file, matches!(saved, Ok(Ok(())))));
            }),
            Work::TellCaughtUp(viewer, ticket) => self.spawn(async move {
                sleep(TELLS_CAUGHT_UP_FOR).await;
                reporter.report(Event::CaughtUpWasTold(viewer, ticket));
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
            Work::Transfer(to_transfer, held) => {
                self.spawn(held.run(to_transfer.run(reporter)));
            }
            Work::WaitForStatusBar(terminal) => self.spawn(async move {
                sleep(READS_STATUS_BAR_EVERY).await;
                reporter.report(Event::StatusBarIsDue(terminal));
            }),
            Work::ReadPage(to_read, held) => self.spawn(held.run(to_read.run(reporter))),
            Work::FollowWorkflow(follow, held) => self.spawn(held.run(follow.run(reporter))),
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
            Work::DeleteRelayToken(address, account) => {
                let under_way = self.under_way.0.clone();
                self.spawn(async move {
                    let deleted = reach.delete_relay_token(&account).await;
                    reporter.report(Event::RelayTokenDeleted(address, deleted));
                    drop(under_way);
                });
            }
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
                    let kept = reach.relay_token(&account, Asking::Never).await;
                    if matches!(kept, Ok(Some(kept)) if kept.text() == token.text()) {
                        reporter.report(Event::RelayTokenChecked(account, checked));
                    }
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
            Work::WaitForUsage(until, held) => {
                let clock = self.services.clock.clone();
                self.spawn(held.run(async move {
                    comes(until, &clock).await;
                    reporter.report(Event::UsageIsDue);
                }));
            }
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

    pub fn saves_ssh(&self, saved: SshInUse) {
        self.services.reach.host_keys.saves(saved);
    }

    pub fn may_share(&self, keys: Vec<SignInKey>) {
        self.services.reach.may_share(keys);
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
        let done = self.errand.run(self.connection, &reporter).await;
        reporter.report(Event::Finished(self.host, self.batch, done));
    }
}

impl Errand {
    fn leaves_something(&self) -> bool {
        match self {
            Self::StartChat(..)
            | Self::Discard(..)
            | Self::AnswerNewDevice(_)
            | Self::MakeInSource(_)
            | Self::CreateWorktree(_) => true,
            Self::ChangeTab(change) => change.leaves_something(),
            Self::Tend(_, duty) => duty.leaves_something(),
            Self::Files(_, duty) => duty.leaves_something(),
            Self::EditText(_, duty) => duty.leaves_something(),
            Self::Shell(_, duty) => duty.leaves_something(),
            _ => false,
        }
    }

    async fn run(self, connection: Arc<Connection>, reporter: &Reporter) -> Done {
        match self {
            Self::Send(chat, id, message) => {
                let result = connection.send(&message).await.map_err(Cause::from);
                Done::Sent(chat, id, result)
            }
            Self::Upload(chat, upload) => {
                let ticket = upload.ticket;
                let content = upload.content.bytes();
                let extension = upload.extension.as_deref();
                let went_on = |sent| {
                    reporter.report(Event::UploadWentOn(chat.clone(), ticket, sent));
                };
                let mut result = Err(UploadTrouble::Unknown);
                let uploading = async {
                    let uploaded = connection.upload(content, extension, went_on).await;
                    result = uploaded.map_err(|error| Cause::from(error).into());
                };
                upload.held.run(uploading).await;
                Done::Uploaded(chat, ticket, result)
            }
            Self::Stop(chat, known) => {
                let result = connection.stop(&known).await.map_err(Cause::from);
                Done::Stopped(chat, result)
            }
            Self::StopElsewhere(chat, known) => {
                let result = connection.stop_other_and_report(&known).await;
                let result = result.map_err(Cause::from);
                Done::StoppedElsewhere(chat, result)
            }
            Self::ForceQuit(chat, known) => {
                let result = connection.force_stop(&known).await.map_err(Cause::from);
                Done::Forced(chat, result)
            }
            Self::ReadNote(read) => Done::NoteRead(read.run(&connection).await),
            Self::ReadChanges(read) => Done::ChangesRead(read.run(&connection).await),
            Self::CheckReview(check) => Done::ReviewChecked(check.run(&connection).await),
            Self::ReadAgents(read) => Done::AgentsRead(read.run(&connection).await),
            Self::StopAgents(stop) => Done::AgentsStopped(stop.run(&connection).await),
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
            Self::Files(host, duty) => Done::Files(host, duty.run(&connection).await),
            Self::EditText(editor, duty) => Done::TextEdited(editor, duty.run(&connection).await),
            Self::Shell(host, duty) => Done::Shell(host, duty.run(&connection).await),
            Self::ReadStatusBar(terminal, pane) => {
                let read = connection.status_bar(&pane).await;
                Done::StatusBarRead(terminal, read.ok().flatten())
            }
            Self::ReadContext(read) => Done::ContextRead(read.run(&connection).await),
            Self::ReadUsage(ToReadUsage { host, agent, anew }) => {
                let read = match anew {
                    true => connection.refresh_plan_usage(&agent.kind()).await,
                    false => connection.plan_usage(&agent.kind()).await,
                };
                Done::UsageRead(host, agent, read)
            }
            Self::ReadOtherUsage(chat, other, anew) => {
                let read = match anew {
                    true => connection.refresh_other_plan_usage(&other).await,
                    false => connection.other_plan_usage(&other).await,
                };
                Done::OtherUsageRead(chat, read)
            }
            Self::ReadHostRelay(number) => Done::HostRelayRead(number, connection.relay().await),
            Self::ReadRelayQuota(host) => Done::RelayQuotaRead(host, connection.relay().await),
            Self::LookAtProject(look) => Done::ProjectSeen(look.run(&connection).await),
            Self::ReadFile(read) => match read.run(&connection, reporter).await {
                Some(read) => Done::FileRead(read),
                None => Done::Discarded,
            },
            Self::LookAtTools(look) => Done::ToolsSeen(look.run(&connection).await),
            Self::AskSource(ask) => Done::SourceTold(Box::new(ask.run(&connection).await)),
            Self::MakeInSource(make) => Done::MadeInSource(make.run(&connection).await),
            Self::ListFolders(list) => Done::FoldersListed(list.run(&connection).await),
            Self::ReadChoices(read) => Done::ChoicesRead(read.run(&connection).await),
            Self::ReadSessions(read) => Done::SessionsRead(read.run(&connection).await),
            Self::ReadSettings(read) => Done::SettingsRead(Box::new(read.run(&connection).await)),
            Self::ReadModels(host, read) => Done::ModelsRead(host, read.run(&connection).await),
            Self::ReadCommands(read) => Done::CommandsRead(read.run(&connection).await),
            Self::Switch(switch) => Done::Switched(Box::new(switch.run(&connection).await)),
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
    pub async fn run(mut self, work: impl Future<Output = ()>) {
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
