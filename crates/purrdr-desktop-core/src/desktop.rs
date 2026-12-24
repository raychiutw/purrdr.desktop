use std::ops::RangeInclusive;
use std::path::PathBuf;

use tokio::sync::{mpsc, oneshot};

use crate::hosts::host_name;
use crate::services::{Event, Progress, Reach, Reporter};
use crate::settings::Settings;
use crate::{
    AddingHost, AppearanceChoice, Columns, Host, HostId, HostStatus, Language, LanguageChoice,
    LeftOnHost, PairingFailure, PairingLink, Panes, Services, SettingsPage, Text, Update, Updates,
    WindowPlacement,
};

pub const SIDEBAR_WIDTHS: RangeInclusive<f32> = 240. ..=400.;

const DEFAULT_SIDEBAR_WIDTH: f32 = 290.;

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    ChooseLanguage(LanguageChoice),
    ChooseAppearance(AppearanceChoice),
    PlaceWindow(WindowPlacement),
    ResizeSidebar(f32),
    ShowSettingsPage(SettingsPage),
    ToggleSidebar(Columns),
    AddHost,
    PairHost(PairingLink),
    PasteAnotherLink,
    CancelAddingHost,
    FinishAddingHost { name: String },
    RenameHost(HostId, String),
    RemoveHost(HostId),
    DismissLeftOnHost,
}

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub language_choice: LanguageChoice,
    pub language: Language,
    pub appearance: AppearanceChoice,
    pub window: Option<WindowPlacement>,
    pub sidebar_width: f32,
    pub settings_page: SettingsPage,
    pub settings_saved: bool,
    pub hosts: Vec<Host>,
    pub adding_host: Option<AddingHost>,
    pub left_on_host: Option<LeftOnHost>,
    sidebar_hidden: bool,
    sidebar_in_front: bool,
}

impl State {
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

pub struct Desktop {
    settings_file: Option<PathBuf>,
    system_languages: Vec<String>,
    state: State,
    services: Services,
    reporter: Reporter,
    updates: Option<Updates>,
    attempt: u64,
    pairing: Option<oneshot::Sender<()>>,
}

impl Desktop {
    pub fn open(
        settings_file: Option<PathBuf>,
        system_languages: Vec<String>,
        services: Services,
    ) -> Self {
        let settings = settings_file
            .as_deref()
            .map(Settings::load)
            .unwrap_or_default();
        let state = State {
            language_choice: settings.language,
            language: settings.language.language(&system_languages),
            appearance: settings.appearance,
            window: settings.window,
            sidebar_width: sidebar_width(settings.sidebar_width.unwrap_or(DEFAULT_SIDEBAR_WIDTH)),
            settings_page: settings.settings_page,
            settings_saved: true,
            hosts: settings.hosts,
            adding_host: None,
            left_on_host: None,
            sidebar_hidden: settings.sidebar_hidden,
            sidebar_in_front: false,
        };
        let (reporter, updates) = mpsc::unbounded_channel();
        let reporter = Reporter(reporter);
        for host in &state.hosts {
            let reach = services.reach.clone();
            services
                .handle
                .spawn(reach.check(host.id.clone(), reporter.clone()));
        }
        Self {
            settings_file,
            system_languages,
            state,
            services,
            reporter,
            updates: Some(Updates(updates)),
            attempt: 0,
            pairing: None,
        }
    }

    pub fn take_updates(&mut self) -> Option<Updates> {
        self.updates.take()
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn apply(&mut self, action: Action) {
        match action {
            Action::ChooseLanguage(choice) => {
                self.state.language_choice = choice;
                self.state.language = choice.language(&self.system_languages);
            }
            Action::ChooseAppearance(choice) => self.state.appearance = choice,
            Action::PlaceWindow(placement) => self.state.window = Some(placement),
            Action::ResizeSidebar(width) => self.state.sidebar_width = sidebar_width(width),
            Action::ShowSettingsPage(page) => self.state.settings_page = page,
            Action::ToggleSidebar(Columns::One) => {
                self.state.sidebar_in_front = !self.state.sidebar_in_front;
                return;
            }
            Action::ToggleSidebar(Columns::Two) => {
                self.state.sidebar_hidden = !self.state.sidebar_hidden;
            }
            Action::AddHost => {
                if matches!(self.state.adding_host, None | Some(AddingHost::Added(_))) {
                    self.state.adding_host = Some(AddingHost::PasteLink { not_a_link: false });
                }
                self.state.sidebar_in_front = false;
                return;
            }
            Action::PairHost(link) => return self.pair_host(link),
            Action::PasteAnotherLink => {
                if matches!(self.state.adding_host, Some(AddingHost::Failed(_))) {
                    self.state.adding_host = Some(AddingHost::PasteLink { not_a_link: false });
                }
                return;
            }
            Action::CancelAddingHost => {
                self.pairing = None;
                self.state.adding_host = None;
                return;
            }
            Action::FinishAddingHost { name } => {
                let Some(AddingHost::Added(host)) = self.state.adding_host.take() else {
                    return;
                };
                self.rename(&host, &name);
            }
            Action::RenameHost(host, name) => self.rename(&host, &name),
            Action::RemoveHost(host) => return self.remove_host(host),
            Action::DismissLeftOnHost => {
                self.state.left_on_host = None;
                return;
            }
        }
        self.state.settings_saved = self.save();
    }

    pub fn receive(&mut self, update: Update) {
        match update.0 {
            Event::Pairing(attempt, progress) if attempt == self.attempt && self.is_pairing() => {
                self.pairing_went_on(progress);
            }
            Event::Pairing(_, Progress::Saved(host)) => {
                self.start(|reach, reporter| reach.discard(host, reporter));
            }
            Event::Pairing(
                _,
                Progress::Failed(PairingFailure::NotSaved { left_on_host: true }),
            )
            | Event::LeftBehind => self.state.left_on_host = Some(LeftOnHost { name: None }),
            Event::Pairing(..) => {}
            Event::Checked(host, status) => {
                if let Some(host) = self.host(&host)
                    && host.status == HostStatus::Checking
                {
                    host.status = status;
                }
            }
            Event::Removed(host, Ok(still_on_host)) => {
                let Some(index) = self.state.hosts.iter().position(|kept| kept.id == host) else {
                    return;
                };
                let host = self.state.hosts.remove(index);
                if still_on_host {
                    self.state.left_on_host = Some(LeftOnHost {
                        name: Some(host.name),
                    });
                }
                if self.state.adding_host == Some(AddingHost::Added(host.id)) {
                    self.state.adding_host = None;
                }
                self.state.settings_saved = self.save();
            }
            Event::Removed(host, Err(_)) => {
                if let Some(host) = self.host(&host) {
                    host.status = HostStatus::NotRemoved;
                }
            }
        }
    }

    fn is_pairing(&self) -> bool {
        matches!(
            self.state.adding_host,
            Some(AddingHost::Connecting | AddingHost::WaitingForApproval(_) | AddingHost::Saving)
        )
    }

    fn pair_host(&mut self, link: PairingLink) {
        if !matches!(self.state.adding_host, Some(AddingHost::PasteLink { .. })) {
            return;
        }
        self.state.adding_host = Some(AddingHost::Connecting);
        self.attempt += 1;
        let attempt = self.attempt;
        let (pairing, cancelled) = oneshot::channel();
        self.pairing = Some(pairing);
        self.start(|reach, reporter| reach.pair(attempt, link, cancelled, reporter));
    }

    fn pairing_went_on(&mut self, progress: Progress) {
        self.state.adding_host = Some(match progress {
            Progress::NotALink => AddingHost::PasteLink { not_a_link: true },
            Progress::WaitingForApproval(code) => AddingHost::WaitingForApproval(code),
            Progress::Saving => AddingHost::Saving,
            Progress::Failed(failure) => AddingHost::Failed(failure),
            Progress::Saved(host) => {
                self.state.hosts.push(Host {
                    id: host.clone(),
                    name: self.unused_name(),
                    status: HostStatus::Ready,
                });
                self.state.settings_saved = self.save();
                if !self.state.settings_saved {
                    self.state.hosts.pop();
                    let attempt = self.attempt;
                    self.start(|reach, reporter| reach.undo(attempt, host, reporter));
                    return;
                }
                AddingHost::Added(host)
            }
        });
    }

    fn unused_name(&self) -> String {
        let name = Text::Host.in_language(self.state.language);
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
        if let Some(name) = host_name(name)
            && let Some(host) = self.host(host)
        {
            host.name = name;
        }
    }

    fn remove_host(&mut self, host: HostId) {
        let Some(removing) = self.host(&host) else {
            return;
        };
        if removing.status == HostStatus::Removing {
            return;
        }
        removing.status = HostStatus::Removing;
        self.start(|reach, reporter| reach.remove(host, reporter));
    }

    fn host(&mut self, id: &HostId) -> Option<&mut Host> {
        self.state.hosts.iter_mut().find(|host| host.id == *id)
    }

    fn start<F: Future<Output = ()> + Send + 'static>(
        &self,
        work: impl FnOnce(Reach, Reporter) -> F,
    ) {
        let work = work(self.services.reach.clone(), self.reporter.clone());
        self.services.handle.spawn(work);
    }

    fn save(&self) -> bool {
        let settings = Settings {
            language: self.state.language_choice,
            appearance: self.state.appearance,
            window: self.state.window.clone(),
            sidebar_width: Some(self.state.sidebar_width),
            sidebar_hidden: self.state.sidebar_hidden,
            settings_page: self.state.settings_page,
            hosts: self.state.hosts.clone(),
        };
        self.settings_file
            .as_deref()
            .is_some_and(|file| settings.save(file).is_ok())
    }
}

fn sidebar_width(width: f32) -> f32 {
    width.clamp(*SIDEBAR_WIDTHS.start(), *SIDEBAR_WIDTHS.end())
}
