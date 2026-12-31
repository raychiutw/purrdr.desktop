use std::collections::{HashMap, HashSet};
use std::fmt;
use std::ops::Range;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use purrdr_relay_client::{self as relay, Connection, Error, SlashCommands};

use crate::built_in_commands::built_in_commands;
use crate::outbox::Composer;
use crate::{ChatKey, HostId, Language};

const BETWEEN_TRIES: [Duration; 3] = [
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(15),
];
const FRESH_FOR: Duration = Duration::from_secs(60);
const RUNS_ON_HOST: char = '!';
const AGENTS_WITH_A_SHELL: [&str; 3] = ["Claude Code", "Antigravity", "Codex"];

pub(crate) fn tells_what_a_shell_printed(agent: &str, host_reads_codex_shell: bool) -> bool {
    match agent {
        "Claude Code" => true,
        "Codex" => host_reads_codex_shell,
        _ => false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caret {
    At(usize),
    Hidden,
    Composing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlashAct {
    Up,
    Down,
    Choose,
    ChooseAt(usize),
    Close,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SlashMenu {
    pub query: String,
    pub is_inline: bool,
    pub missing: Option<MissingCommands>,
    pub list: SlashList,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissingCommands {
    NotKnown,
    NotRead,
}

#[derive(Clone, PartialEq, Eq)]
pub enum SlashList {
    Loading,
    Commands {
        commands: Vec<SlashCommand>,
        highlighted: usize,
        may_be_incomplete: bool,
    },
    NoMatches,
    NotListed,
    HostTooOld,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SlashCommand {
    pub prefix: char,
    pub name: String,
    pub argument_hint: Option<String>,
    pub summary: String,
    pub source: CommandSource,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CommandSource {
    BuiltIn,
    Project,
    Personal,
    Plugin(Option<String>),
    Other,
}

impl fmt::Debug for SlashMenu {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SlashMenu(..)")
    }
}

impl SlashMenu {
    pub fn highlighted(&self) -> Option<&SlashCommand> {
        match &self.list {
            SlashList::Commands {
                commands,
                highlighted,
                ..
            } => commands.get(*highlighted),
            _ => None,
        }
    }

    pub fn place(&self) -> Option<usize> {
        match self.list {
            SlashList::Commands { highlighted, .. } => Some(highlighted),
            _ => None,
        }
    }

    pub fn lists_slashes(&self) -> bool {
        self.highlighted().is_some_and(|it| it.prefix == '/')
    }

    fn commands(&self) -> &[SlashCommand] {
        match &self.list {
            SlashList::Commands { commands, .. } => commands,
            _ => &[],
        }
    }
}

impl SlashCommand {
    fn key(&self) -> (char, &str) {
        (self.prefix, &self.name)
    }

    fn rank(&self, query: &str) -> Option<usize> {
        let name = self.name.to_lowercase();
        if name.starts_with(query) {
            Some(0)
        } else if name.contains(query) {
            Some(1)
        } else {
            self.summary.to_lowercase().contains(query).then_some(2)
        }
    }
}

impl From<&relay::SlashCommand> for SlashCommand {
    fn from(listed: &relay::SlashCommand) -> Self {
        Self {
            prefix: listed.prefix,
            name: listed.name.clone(),
            argument_hint: listed.argument_hint.clone(),
            summary: listed.summary.clone().unwrap_or_default(),
            source: match &listed.source {
                relay::CommandSource::Project => CommandSource::Project,
                relay::CommandSource::User => CommandSource::Personal,
                relay::CommandSource::Plugin { name } => CommandSource::Plugin(name.clone()),
                _ => CommandSource::Other,
            },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Trigger {
    start: usize,
    end: usize,
    prefix: char,
    is_inline: bool,
}

impl Trigger {
    fn before(draft: &str, caret: usize) -> Option<Self> {
        let before = draft.get(..caret)?;
        let start = before.rfind(['/', '$'])?;
        let prefix = before[start..].chars().next()?;
        let mut name = before[start + prefix.len_utf8()..].chars();
        let is_part = |letter: char| letter.is_alphanumeric() || matches!(letter, '_' | ':' | '-');
        if !name.all(is_part) {
            return None;
        }
        let is_inline = match before[..start].chars().next_back() {
            None => false,
            Some(letter) if letter.is_whitespace() => true,
            Some(_) => return None,
        };
        Some(Self {
            start,
            end: caret,
            prefix,
            is_inline,
        })
    }

    fn query(self, draft: &str) -> &str {
        &draft[self.start + self.prefix.len_utf8()..self.end]
    }

    fn filled_with(self, command: &SlashCommand, draft: &str) -> (String, usize) {
        let (before, after) = (&draft[..self.start], &draft[self.end..]);
        let next = after.chars().next().filter(|letter| letter.is_whitespace());
        let word = format!("{before}{}{}", command.prefix, command.name);
        let caret = word.len() + next.map_or(1, char::len_utf8);
        let space = if next.is_some() { "" } else { " " };
        (format!("{word}{space}{after}"), caret)
    }
}

struct Filled {
    draft: Arc<str>,
    caret: usize,
    argument_hint: String,
}

#[derive(Default)]
struct Writing {
    draft: Arc<str>,
    caret: Option<usize>,
    trigger: Option<Trigger>,
    closed_at: Option<usize>,
    highlighted: Option<(char, String)>,
    filled: Option<Filled>,
    was_for_host: bool,
    composes_for_host: Option<bool>,
}

#[derive(Default)]
enum Known {
    #[default]
    NotYet,
    NoList,
    HostTooOld,
    Failed,
    Listed(SlashCommands),
}

#[derive(Default)]
struct Kept {
    writing: Writing,
    known: Known,
    sees: Option<(Option<String>, Option<relay::ConversationId>)>,
    read_at: Option<SystemTime>,
    is_due: bool,
    reading: Option<u64>,
    waiting: Option<u64>,
    tries: usize,
    is_disappointed: bool,
}

pub(crate) struct ToReadCommands {
    ticket: u64,
    key: ChatKey,
    chat: relay::Chat,
    other: Option<relay::OtherChat>,
}

pub(crate) struct CommandsRead {
    ticket: u64,
    key: ChatKey,
    listed: Result<Option<SlashCommands>, Error>,
}

impl ToReadCommands {
    pub async fn run(self, connection: &Connection) -> CommandsRead {
        CommandsRead {
            ticket: self.ticket,
            listed: match &self.other {
                Some(other) => connection.other_slash_commands(other).await,
                None => connection.slash_commands(&self.chat).await,
            },
            key: self.key,
        }
    }
}

#[derive(Default)]
pub(crate) struct SlashBook {
    chats: HashMap<ChatKey, Kept>,
    last_ticket: u64,
}

impl SlashBook {
    fn ticket(&mut self) -> u64 {
        self.last_ticket += 1;
        self.last_ticket
    }

    pub fn write(&mut self, key: &ChatKey, draft: &Arc<str>, caret: Caret, now: SystemTime) {
        let kept = self.chats.entry(key.clone()).or_default();
        let writing = &mut kept.writing;
        writing.draft = draft.clone();
        if caret == Caret::Composing {
            writing
                .composes_for_host
                .get_or_insert(writing.was_for_host);
        } else {
            writing.composes_for_host = None;
            writing.was_for_host = is_for_host(draft);
        }
        writing.caret = match caret {
            Caret::At(caret) => Some(caret),
            Caret::Hidden | Caret::Composing => None,
        };
        let next = writing
            .caret
            .and_then(|caret| Trigger::before(draft, caret));
        if next.map(|trigger| trigger.start) != writing.closed_at {
            writing.closed_at = None;
        }
        if next == writing.trigger {
            return;
        }
        writing.trigger = next;
        writing.highlighted = None;
        if next.is_some_and(|trigger| kept.may_list(trigger.prefix)) {
            kept.refresh(now);
        }
    }

    pub fn act(
        &mut self,
        key: &ChatKey,
        act: SlashAct,
        draft: &str,
        menu: &SlashMenu,
    ) -> Option<Arc<str>> {
        let writing = &mut self.chats.get_mut(key)?.writing;
        let commands = menu.commands();
        let now = menu.highlighted().map(SlashCommand::key);
        let now = commands.iter().position(|it| Some(it.key()) == now);
        let place = match act {
            SlashAct::Close => {
                writing.closed_at = writing.trigger.map(|trigger| trigger.start);
                return None;
            }
            SlashAct::Up => now?.saturating_sub(1),
            SlashAct::Down => (now? + 1).min(commands.len() - 1),
            SlashAct::Choose => now?,
            SlashAct::ChooseAt(place) => place,
        };
        let command = commands.get(place)?;
        if matches!(act, SlashAct::Up | SlashAct::Down) {
            writing.highlighted = Some((command.prefix, command.name.clone()));
            return None;
        }
        let (filled, caret) = writing.trigger.take()?.filled_with(command, draft);
        let filled: Arc<str> = filled.into();
        writing.caret = Some(caret);
        writing.draft = filled.clone();
        writing.highlighted = None;
        writing.filled = command.argument_hint.clone().map(|argument_hint| Filled {
            draft: filled.clone(),
            caret,
            argument_hint,
        });
        Some(filled)
    }

    pub fn opened(&mut self, key: &ChatKey, now: SystemTime) {
        if let Some(kept) = self.chats.get_mut(key) {
            kept.refresh(now);
        }
    }

    pub fn wants_a_read(
        &mut self,
        key: &ChatKey,
        chat: &relay::Chat,
        other: Option<&relay::OtherChat>,
    ) -> Option<ToReadCommands> {
        let ticket = self.ticket();
        let kept = self.chats.entry(key.clone()).or_default();
        let sees = (chat.agent.clone(), chat.conversation.clone());
        if kept.sees.as_ref() != Some(&sees) {
            let known = kept.sees.replace(sees);
            if known.is_some_and(|(agent, _)| agent != chat.agent) {
                kept.known = Known::NotYet;
                kept.reading = None;
            }
            kept.start_over();
        }
        if !kept.is_due || kept.reading.is_some() {
            return None;
        }
        kept.is_due = false;
        kept.waiting = None;
        kept.reading = Some(ticket);
        Some(ToReadCommands {
            ticket,
            key: key.clone(),
            chat: chat.clone(),
            other: other.cloned(),
        })
    }

    pub fn read(&mut self, read: CommandsRead, now: SystemTime) {
        let Some(kept) = self.chats.get_mut(&read.key) else {
            return;
        };
        if kept.reading.take_if(|it| *it == read.ticket).is_none() {
            return;
        }
        kept.is_disappointed = match read.listed {
            Ok(Some(listed)) => {
                let is_cut = listed.truncated;
                if !is_cut {
                    kept.read_at = Some(now);
                }
                if !is_cut || !kept.has_whole_list() {
                    kept.known = Known::Listed(listed);
                }
                is_cut
            }
            Ok(None) => {
                kept.known = Known::NoList;
                false
            }
            Err(Error::HostTooOld) => {
                kept.known = Known::HostTooOld;
                false
            }
            Err(_) => {
                if !matches!(kept.known, Known::Listed(_)) {
                    kept.known = Known::Failed;
                }
                true
            }
        };
        if !kept.is_disappointed {
            kept.tries = 0;
        }
    }

    pub fn wait(&mut self, key: &ChatKey) -> Option<(u64, Duration)> {
        let ticket = self.ticket();
        let kept = self.chats.get_mut(key)?;
        if !kept.is_disappointed || kept.is_due || kept.reading.is_some() || kept.waiting.is_some()
        {
            return None;
        }
        let time = BETWEEN_TRIES.get(kept.tries)?;
        kept.tries += 1;
        kept.waiting = Some(ticket);
        Some((ticket, *time))
    }

    pub fn waited(&mut self, ticket: u64) {
        for kept in self.chats.values_mut() {
            if kept.waiting.take_if(|waits| *waits == ticket).is_some() {
                kept.is_due = true;
            }
        }
    }

    pub fn host_changed(&mut self, host: &HostId) {
        let chats = self.chats.iter_mut().filter(|(key, _)| key.host() == host);
        for (_, kept) in chats {
            if matches!(kept.known, Known::HostTooOld) {
                kept.known = Known::NotYet;
            }
            kept.start_over();
        }
    }

    pub fn forget(&mut self, host: &HostId) {
        self.chats.retain(|key, _| key.host() != host);
    }

    pub fn show(
        &self,
        key: &ChatKey,
        agent: Option<&str>,
        language: Language,
        composer: &mut Composer,
    ) {
        let Some(kept) = self.chats.get(key) else {
            return;
        };
        let writing = &kept.writing;
        let draft = composer.draft.clone();
        let is_as_written = writing.draft == draft;
        composer.caret = writing.caret.filter(|_| is_as_written);
        if composer.blocked.is_some() {
            return;
        }
        let is_elsewhere = key.source().is_some();
        let is_for_host = is_for_host(&draft);
        composer.runs_on_host = !is_elsewhere
            && writing.composes_for_host.unwrap_or(is_for_host)
            && agent.is_some_and(|agent| AGENTS_WITH_A_SHELL.contains(&agent));
        composer.argument_hint = writing.hint(&draft);
        if !draft.contains(['/', '$']) {
            return;
        }
        let commands = kept.commands(agent, language, is_elsewhere);
        let trigger = writing
            .trigger
            .filter(|_| is_as_written && !composer.attaching.is_uploading)
            .filter(|trigger| writing.closed_at != Some(trigger.start));
        composer.slash_menu =
            trigger.and_then(|trigger| kept.menu(trigger, &draft, &commands, agent, is_elsewhere));
        let open = trigger.filter(|_| {
            let menu = composer.slash_menu.as_ref();
            menu.is_some_and(|menu| !menu.is_inline || menu.highlighted().is_some())
        });
        composer.commands = named(&draft, &commands, open);
    }
}

impl Writing {
    fn hint(&self, draft: &Arc<str>) -> Option<String> {
        let filled = self.filled.as_ref()?;
        let is_there = self.caret == Some(filled.caret) && *draft == filled.draft;
        let ends_line = draft.get(filled.caret..)?;
        let ends_line = ends_line.is_empty() || ends_line.starts_with('\n');
        (is_there && ends_line).then(|| filled.argument_hint.clone())
    }
}

impl Kept {
    fn start_over(&mut self) {
        self.is_due = true;
        self.tries = 0;
        self.waiting = None;
        self.is_disappointed = false;
    }

    fn refresh(&mut self, now: SystemTime) {
        let is_old = match &self.known {
            Known::NotYet | Known::NoList | Known::HostTooOld => false,
            Known::Failed => true,
            Known::Listed(listed) => {
                let age = self.read_at.and_then(|at| now.duration_since(at).ok());
                listed.truncated || age.is_none_or(|age| age > FRESH_FOR)
            }
        };
        if is_old && self.reading.is_none() && self.waiting.is_none() {
            self.start_over();
        }
    }

    fn may_list(&self, prefix: char) -> bool {
        match &self.known {
            Known::Listed(listed) if prefix != '/' && !listed.truncated => {
                listed.commands.iter().any(|it| it.prefix == prefix)
            }
            _ => true,
        }
    }

    fn has_whole_list(&self) -> bool {
        matches!(&self.known, Known::Listed(listed) if !listed.truncated)
    }

    fn commands(
        &self,
        agent: Option<&str>,
        language: Language,
        is_elsewhere: bool,
    ) -> Vec<SlashCommand> {
        let listed = match &self.known {
            Known::Listed(listed) => listed.commands.as_slice(),
            Known::Failed => &[],
            Known::NoList if is_elsewhere => &[],
            Known::NotYet | Known::NoList | Known::HostTooOld => return Vec::new(),
        };
        let built_in = agent.and_then(|agent| built_in_commands(agent, language));
        let built_in = built_in.into_iter().flatten().map(|it| SlashCommand {
            prefix: '/',
            name: it.name.to_owned(),
            argument_hint: it.argument_hint.map(str::to_owned),
            summary: it.summary.to_owned(),
            source: CommandSource::BuiltIn,
        });
        in_order(built_in.chain(listed.iter().map(SlashCommand::from)))
    }

    fn menu(
        &self,
        trigger: Trigger,
        draft: &str,
        commands: &[SlashCommand],
        agent: Option<&str>,
        is_elsewhere: bool,
    ) -> Option<SlashMenu> {
        let query = trigger.query(draft);
        let missing = match self.known {
            Known::NoList if is_elsewhere => Some(MissingCommands::NotKnown),
            Known::Failed if is_elsewhere => Some(MissingCommands::NotRead),
            _ => None,
        };
        let menu = |list| SlashMenu {
            query: query.to_owned(),
            is_inline: trigger.is_inline,
            missing,
            list,
        };
        let is_slash = trigger.prefix == '/';
        let has_commands = is_elsewhere
            || agent.is_some_and(|agent| built_in_commands(agent, Language::English).is_some());
        match self.known {
            Known::NoList if !is_elsewhere => return None,
            Known::NotYet => {
                return (is_slash && has_commands).then(|| menu(SlashList::Loading));
            }
            Known::HostTooOld => {
                let is_asking = !trigger.is_inline || query.is_empty();
                let shows = is_slash && has_commands && is_asking;
                return shows.then(|| menu(SlashList::HostTooOld));
            }
            Known::Failed | Known::NoList | Known::Listed(_) => {}
        }
        let offered = commands.iter().filter(|it| {
            it.prefix == trigger.prefix
                && !(trigger.is_inline && it.source == CommandSource::BuiltIn)
        });
        let offered: Vec<_> = offered.collect();
        if offered.is_empty() {
            let is_said = missing.is_some() && is_slash && !trigger.is_inline;
            return is_said.then(|| menu(SlashList::NotListed));
        }
        let wanted = query.to_lowercase();
        let mut found: Vec<_> = offered
            .into_iter()
            .filter_map(|it| Some((it.rank(&wanted)?, it)))
            .collect();
        found.sort_by_key(|(rank, _)| *rank);
        let commands: Vec<_> = found.into_iter().map(|(_, it)| it.clone()).collect();
        if commands.is_empty() {
            let is_said = is_slash && !trigger.is_inline;
            let list = match missing {
                Some(_) => SlashList::NotListed,
                None => SlashList::NoMatches,
            };
            return is_said.then(|| menu(list));
        }
        let known = self.writing.highlighted.as_ref();
        let highlighted = known.and_then(|(prefix, name)| {
            let mut commands = commands.iter();
            commands.position(|it| it.key() == (*prefix, name))
        });
        Some(menu(SlashList::Commands {
            commands,
            highlighted: highlighted.unwrap_or(0),
            may_be_incomplete: !self.has_whole_list(),
        }))
    }
}

fn is_for_host(draft: &str) -> bool {
    draft.trim_start().starts_with(RUNS_ON_HOST)
}

fn in_order(commands: impl Iterator<Item = SlashCommand>) -> Vec<SlashCommand> {
    let mut commands: Vec<_> = commands.collect();
    let mut summaries = HashMap::new();
    for command in commands.iter().filter(|it| !it.summary.is_empty()) {
        let key = (command.prefix, command.name.clone());
        summaries
            .entry(key)
            .or_insert_with(|| command.summary.clone());
    }
    commands.sort_by(|one, other| (&one.source, &one.name).cmp(&(&other.source, &other.name)));
    let mut seen = HashSet::new();
    commands.retain(|it| seen.insert((it.prefix, it.name.clone())));
    for command in commands.iter_mut().filter(|it| it.summary.is_empty()) {
        let key = (command.prefix, command.name.clone());
        command.summary = summaries.get(&key).cloned().unwrap_or_default();
    }
    commands
}

fn named(draft: &str, commands: &[SlashCommand], open: Option<Trigger>) -> Vec<Range<usize>> {
    let is_known = |word: &str| {
        let mut commands = commands.iter();
        commands.any(|it| {
            it.source != CommandSource::BuiltIn && word.strip_prefix(it.prefix) == Some(&*it.name)
        })
    };
    let mut start = 0;
    let mut found = Vec::new();
    for word in draft.split_inclusive(char::is_whitespace) {
        let place = start;
        start += word.len();
        let word = word.trim_end_matches(char::is_whitespace);
        if word.is_empty() {
            continue;
        }
        let range = place..place + word.len();
        let is_open = open.is_some_and(|open| open.start == place && open.end == range.end);
        let leads =
            place == 0 && word.len() > 1 && word.starts_with('/') && !word[1..].contains('/');
        if is_open || leads || is_known(word) {
            found.push(range);
        }
    }
    found
}
