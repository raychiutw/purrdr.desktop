use purrdr_relay_client::{
    AgentKind, AgentLaunch, Connection, Error, LaunchEffort, LaunchModel, LaunchOptions,
    PermissionMode, PermissionModes,
};

#[derive(Clone, PartialEq, Eq)]
pub struct LaunchChoices {
    pub models: Setting<LaunchModel>,
    pub efforts: Setting<LaunchEffort>,
    pub modes: Setting<PermissionMode>,
    pub effort_may_be_ignored: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub enum Setting<T> {
    Loading,
    NotOffered,
    HostTooOld,
    Unreadable {
        chosen: Option<T>,
    },
    Known {
        choices: Vec<T>,
        default: Option<T>,
        chosen: Option<T>,
    },
}

impl<T: Clone + PartialEq> Setting<T> {
    pub(crate) fn of(choices: Vec<T>, default: Option<T>, chosen: Option<&T>) -> Self {
        if choices.is_empty() {
            return Self::NotOffered;
        }
        Self::Known {
            chosen: chosen.filter(|chosen| choices.contains(chosen)).cloned(),
            choices,
            default,
        }
    }

    pub(crate) fn missing(error: Error, chosen: Option<&T>) -> Self {
        match error {
            Error::HostTooOld => Self::HostTooOld,
            Error::OptionsUnavailable => Self::NotOffered,
            _ => Self::Unreadable {
                chosen: chosen.cloned(),
            },
        }
    }

    pub(crate) fn into_standing(self) -> Option<T> {
        match self {
            Self::Known {
                chosen, default, ..
            } => chosen.or(default),
            other => other.into_chosen(),
        }
    }

    pub(crate) fn into_chosen(self) -> Option<T> {
        match self {
            Self::Known { chosen, .. } | Self::Unreadable { chosen } => chosen,
            Self::Loading | Self::NotOffered | Self::HostTooOld => None,
        }
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub(crate) struct Chosen {
    model: Option<LaunchModel>,
    effort: Option<LaunchEffort>,
    mode: Option<PermissionMode>,
}

impl Chosen {
    pub fn mode(&self) -> Option<PermissionMode> {
        self.mode
    }

    pub fn on(&self, launch: AgentLaunch) -> Result<AgentLaunch, Error> {
        launch
            .with_options(self.model.as_ref(), self.effort.as_ref())?
            .with_permission_mode(self.mode)
    }
}

pub(crate) struct ToReadChoices {
    ticket: u64,
    agent: AgentKind,
    is_to_resume: bool,
}

pub(crate) struct ChoicesRead {
    ticket: u64,
    options: Result<LaunchOptions, Error>,
    modes: Result<Option<PermissionModes>, Error>,
}

impl ToReadChoices {
    pub async fn run(self, connection: &Connection) -> ChoicesRead {
        let modes = async {
            match self.is_to_resume {
                true => Ok(None),
                false => connection.permission_modes(&self.agent).await,
            }
        };
        let (options, modes) = tokio::join!(connection.launch_options(&self.agent), modes);
        ChoicesRead {
            ticket: self.ticket,
            options,
            modes,
        }
    }
}

type Options = Result<LaunchOptions, Error>;
type Modes = Result<Option<PermissionModes>, Error>;

#[derive(Default)]
enum Look {
    #[default]
    Wanted,
    UnderWay(u64),
    Done,
    Failed {
        wait: Option<u64>,
    },
}

#[derive(Default)]
pub(crate) struct Choosing {
    look: Look,
    known: Option<(Options, Modes)>,
    chosen: Chosen,
    is_to_resume: bool,
}

impl Choosing {
    pub fn to_resume() -> Self {
        Self {
            is_to_resume: true,
            ..Self::default()
        }
    }

    pub fn read_again(&mut self) {
        self.look = Look::Wanted;
    }

    pub fn host_changed(&mut self) {
        let is_failure = |error: &Error| *error != Error::OptionsUnavailable;
        let has_failed = self.known.as_ref().is_some_and(|(options, modes)| {
            options.as_ref().is_err_and(is_failure) || modes.as_ref().is_err_and(is_failure)
        });
        if has_failed && !matches!(self.look, Look::UnderWay(_)) {
            self.read_again();
        }
    }

    pub fn wait(&mut self) -> Option<&mut Option<u64>> {
        match &mut self.look {
            Look::Failed { wait } => Some(wait),
            _ => None,
        }
    }

    pub fn waited(&mut self, ticket: u64) {
        if matches!(self.look, Look::Failed { wait } if wait == Some(ticket)) {
            self.read_again();
        }
    }

    pub fn wants_a_look(&mut self, ticket: u64, agent: &AgentKind) -> Option<ToReadChoices> {
        if !matches!(self.look, Look::Wanted) {
            return None;
        }
        self.look = Look::UnderWay(ticket);
        let agent = agent.clone();
        Some(ToReadChoices {
            ticket,
            agent,
            is_to_resume: self.is_to_resume,
        })
    }

    pub fn is_reading(&self, read: &ChoicesRead) -> bool {
        matches!(self.look, Look::UnderWay(ticket) if ticket == read.ticket)
    }

    pub fn read(&mut self, read: ChoicesRead) {
        if self.is_reading(&read) {
            let is_passing =
                |error: &Error| !matches!(error, Error::HostTooOld | Error::OptionsUnavailable);
            let will_change = read.options.as_ref().is_err_and(is_passing)
                || read.modes.as_ref().is_err_and(is_passing);
            self.look = match will_change {
                true => Look::Failed { wait: None },
                false => Look::Done,
            };
            self.known = Some((read.options, read.modes));
            self.drop_what_is_not_offered();
        }
    }

    pub fn choose_model(&mut self, model: Option<LaunchModel>) {
        self.chosen.model = model;
        self.drop_what_is_not_offered();
    }

    pub fn choose_effort(&mut self, effort: Option<LaunchEffort>) {
        self.chosen.effort = effort;
        self.drop_what_is_not_offered();
    }

    pub fn choose_mode(&mut self, mode: Option<PermissionMode>) {
        self.chosen.mode = mode;
        self.drop_what_is_not_offered();
    }

    pub fn chosen(&self) -> &Chosen {
        &self.chosen
    }

    pub fn shown(&self) -> LaunchChoices {
        let Some((options, modes)) = &self.known else {
            return LaunchChoices {
                models: Setting::Loading,
                efforts: Setting::Loading,
                modes: Setting::Loading,
                effort_may_be_ignored: false,
            };
        };
        let (models, efforts) = match options {
            Ok(options) => {
                let models = options.models.iter();
                let default = models
                    .clone()
                    .find(|model| Some(&model.id) == options.default_model.as_ref());
                let model = self.chosen.model.as_ref();
                let model = models.clone().find(|kept| Some(*kept) == model);
                let model = model.or(default);
                let efforts = model.map(|model| model.efforts.clone()).unwrap_or_default();
                let effort = model.and_then(|model| model.default_effort.as_ref());
                let effort = efforts.iter().find(|kept| Some(&kept.id) == effort);
                let effort = effort.cloned();
                (
                    Setting::of(
                        options.models.clone(),
                        default.cloned(),
                        self.chosen.model.as_ref(),
                    ),
                    Setting::of(efforts, effort, self.chosen.effort.as_ref()),
                )
            }
            Err(error) => {
                let effort = self.chosen.effort.as_ref();
                let efforts = match effort {
                    Some(_) => Setting::missing(*error, effort),
                    None => Setting::NotOffered,
                };
                (
                    Setting::missing(*error, self.chosen.model.as_ref()),
                    efforts,
                )
            }
        };
        let refuses = |takes: fn(&LaunchOptions) -> bool| {
            self.is_to_resume && options.as_ref().is_ok_and(|options| !takes(options))
        };
        let models = match refuses(|options| options.resume_with_model) {
            true => Setting::NotOffered,
            false => models,
        };
        let efforts = match refuses(|options| options.resume_with_effort) {
            true => Setting::NotOffered,
            false => efforts,
        };
        let modes = match modes {
            Ok(Some(modes)) => Setting::of(
                modes.modes.clone(),
                modes.default,
                self.chosen.mode.as_ref(),
            ),
            Ok(None) => Setting::NotOffered,
            Err(error) => Setting::missing(*error, self.chosen.mode.as_ref()),
        };
        LaunchChoices {
            models,
            efforts,
            modes,
            effort_may_be_ignored: self.chosen.effort.is_some()
                && options
                    .as_ref()
                    .is_ok_and(|options| options.effort_may_be_ignored),
        }
    }

    fn drop_what_is_not_offered(&mut self) {
        let shown = self.shown();
        self.chosen = Chosen {
            model: shown.models.into_chosen(),
            effort: shown.efforts.into_chosen(),
            mode: shown.modes.into_chosen(),
        };
    }
}
