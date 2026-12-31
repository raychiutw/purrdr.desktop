use std::fs::{self, File};
use std::hash::{Hash, Hasher};
use std::io::{self, BufRead as _, BufReader, Read as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use jiff::Timestamp;
use purrdr_relay_client::{ConversationId, LastMessage};
use serde::{Deserialize, Serialize};

use crate::message::Prepared;
use crate::private_files::{self, UNFINISHED};
use crate::{Chat, ChatAbilities, ChatKey, ChatStatus};

const FORMAT: u32 = 1;
const MOST_CHATS: usize = 200;
const MEGABYTE: u64 = 1024 * 1024;
pub(crate) const MOST_BYTES: u64 = 32 * MEGABYTE;
const MOST_BYTES_OF_A_CHAT: usize = 4 * 1024 * 1024;
const LONGEST_FIRST_LINE: u64 = 64 * 1024;
const EXTENSION: &str = "jsonl";
const HASH_START: u64 = 0xcbf2_9ce4_8422_2325;
const HASH_STEP: u64 = 0x0000_0100_0000_01b3;

pub fn told_size(size: u64) -> String {
    let (size, unit) = if size < MEGABYTE {
        (size.div_ceil(1024) * 10, "KB")
    } else {
        ((size * 10).div_ceil(MEGABYTE), "MB")
    };
    match size % 10 {
        0 => format!("{} {unit}", size / 10),
        tenth => format!("{}.{tenth} {unit}", size / 10),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Session(u64);

impl Session {
    pub fn of(conversation: &ConversationId) -> Self {
        let mut hash = StableHash::default();
        conversation.hash(&mut hash);
        Self(hash.finish())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct LastSaid(u64);

impl LastSaid {
    pub fn of(message: &LastMessage) -> Option<Self> {
        let at = message.sent_at.as_ref()?;
        let mut hash = StableHash::default();
        (&message.text, at, message.from_user).hash(&mut hash);
        Some(Self(hash.finish()))
    }
}

pub(crate) struct StableHash(u64);

impl Default for StableHash {
    fn default() -> Self {
        Self(HASH_START)
    }
}

impl Hasher for StableHash {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        self.0 = bytes.iter().fold(self.0, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(HASH_STEP)
        });
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct About {
    format: u32,
    pub chat: ChatKey,
    name: String,
    workspace: String,
    agent: Option<String>,
    last_message: Option<String>,
    last_active: Option<Timestamp>,
    last_reply: Option<Timestamp>,
    pub session: Option<Session>,
    pub read_at: Option<Timestamp>,
    pub has_older: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    elsewhere: Option<Elsewhere>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Elsewhere {
    source_name: Option<String>,
    group: Option<String>,
    abilities: ChatAbilities,
    #[serde(default)]
    last_said: Option<LastSaid>,
}

impl About {
    pub fn of(chat: &Chat, conversation: Option<&ConversationId>) -> Self {
        Self {
            format: FORMAT,
            chat: chat.key.clone(),
            name: chat.name.clone(),
            workspace: chat.workspace.clone(),
            agent: chat.agent.clone(),
            last_message: chat.last_message().map(str::to_owned),
            last_active: chat.last_active,
            last_reply: chat.last_reply,
            session: conversation
                .filter(|_| chat.key.source().is_none())
                .map(Session::of),
            read_at: None,
            has_older: false,
            elsewhere: chat.key.source().map(|_| Elsewhere {
                source_name: chat.source_name.clone(),
                group: chat.group.clone(),
                abilities: chat.abilities,
                last_said: chat.last_said,
            }),
        }
    }

    pub fn shown(&self, host: &str) -> Chat {
        let elsewhere = self.elsewhere.as_ref();
        Chat {
            key: self.chat.clone(),
            name: self.name.clone(),
            host: host.to_owned(),
            workspace: self.workspace.clone(),
            agent: self.agent.clone(),
            status: ChatStatus::Unknown,
            last_active: self.last_active,
            last_reply: self.last_reply,
            last_message: self.last_message.clone(),
            last_said: elsewhere.and_then(|elsewhere| elsewhere.last_said),
            group: elsewhere.and_then(|elsewhere| elsewhere.group.clone()),
            abilities: elsewhere.map_or(ChatAbilities::IN_HERDR, |elsewhere| elsewhere.abilities),
            source_name: elsewhere.and_then(|elsewhere| elsewhere.source_name.clone()),
            group_members: None,
            background: None,
            doing_now: None,
            source_trouble: None,
            has_ended: false,
        }
    }
}

#[derive(Clone)]
pub(crate) struct Kept {
    pub about: Arc<About>,
    pub bytes: u64,
    file: PathBuf,
    used_at: SystemTime,
}

pub(crate) struct Copy {
    pub about: Arc<About>,
    pub messages: Vec<Arc<Prepared>>,
}

pub(crate) struct OfflineFiles {
    folder: PathBuf,
    kept: Vec<Kept>,
}

impl OfflineFiles {
    pub fn open(folder: PathBuf) -> Self {
        let mut kept = Vec::new();
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let file = entry.path();
            match file.extension().and_then(|extension| extension.to_str()) {
                Some(EXTENSION) => match described(&file) {
                    Ok(found) => kept.push(found),
                    Err(_) => drop(private_files::remove(&file)),
                },
                Some(UNFINISHED) => drop(private_files::remove(&file)),
                _ => {}
            }
        }
        Self { folder, kept }
    }

    pub fn kept(&self) -> &[Kept] {
        &self.kept
    }

    pub fn read(&mut self, chat: &ChatKey, now: SystemTime) -> Option<Copy> {
        let place = self.place(chat)?;
        let kept = &mut self.kept[place];
        match contents(&kept.file) {
            Ok(messages) => {
                kept.used_at = now;
                let file = File::options().append(true).open(&kept.file);
                file.and_then(|file| file.set_modified(now)).ok();
                Some(Copy {
                    about: kept.about.clone(),
                    messages,
                })
            }
            Err(_) => {
                private_files::remove(&kept.file).ok();
                self.kept.remove(place);
                None
            }
        }
    }

    pub fn write(
        &mut self,
        mut about: About,
        messages: &[Arc<Prepared>],
        now: SystemTime,
    ) -> io::Result<()> {
        let room = MOST_BYTES_OF_A_CHAT.saturating_sub(line(&about)?.len());
        let (lines, is_cut) = newest(messages, room)?;
        if lines.is_empty() {
            self.remove(|kept| kept.about.chat == about.chat);
            return Ok(());
        }
        about.has_older |= is_cut;
        let mut contents = line(&about)?;
        for line in lines.iter().rev() {
            contents.extend_from_slice(line);
        }
        if !self.folder.is_dir() {
            private_files::make_folder(&self.folder)?;
            private_files::leave_out_of_backups(&self.folder);
        }
        let file = self.folder.join(file_name(&about.chat));
        private_files::write(&file, &contents)?;
        File::options()
            .append(true)
            .open(&file)
            .and_then(|file| file.set_modified(now))
            .ok();
        self.kept.retain(|kept| kept.about.chat != about.chat);
        self.kept.push(Kept {
            about: Arc::new(about),
            bytes: contents.len() as u64,
            file,
            used_at: now,
        });
        self.make_room();
        Ok(())
    }

    pub fn remove(&mut self, goes: impl Fn(&Kept) -> bool) -> u64 {
        let mut freed = 0;
        self.kept.retain(|kept| {
            let is_gone = goes(kept) && private_files::remove(&kept.file).is_ok();
            freed += if is_gone { kept.bytes } else { 0 };
            !is_gone
        });
        freed
    }

    fn make_room(&mut self) {
        let latest = self.kept.pop();
        self.kept.sort_by_key(|kept| kept.used_at);
        self.kept.extend(latest);
        let mut chats = self.kept.len();
        let mut bytes: u64 = self.kept.iter().map(|kept| kept.bytes).sum();
        self.kept.retain(|kept| {
            let is_too_much = chats > MOST_CHATS || bytes > MOST_BYTES;
            if !is_too_much || private_files::remove(&kept.file).is_err() {
                return true;
            }
            chats -= 1;
            bytes -= kept.bytes;
            false
        });
    }

    fn place(&self, chat: &ChatKey) -> Option<usize> {
        self.kept.iter().position(|kept| kept.about.chat == *chat)
    }
}

fn file_name(chat: &ChatKey) -> String {
    let mut hash = StableHash::default();
    hash.write(chat.to_string().as_bytes());
    format!("{:016x}.{EXTENSION}", hash.finish())
}

fn line(value: &impl Serialize) -> io::Result<Vec<u8>> {
    let mut line = serde_json::to_vec(value)?;
    line.push(b'\n');
    Ok(line)
}

fn newest(messages: &[Arc<Prepared>], mut room: usize) -> io::Result<(Vec<Vec<u8>>, bool)> {
    let mut lines = Vec::new();
    for message in messages.iter().rev() {
        let line = line(message)?;
        let Some(left) = room.checked_sub(line.len()) else {
            return Ok((lines, true));
        };
        room = left;
        lines.push(line);
    }
    Ok((lines, false))
}

fn described(file: &Path) -> io::Result<Kept> {
    let opened = File::open(file)?;
    let about = opened.metadata()?;
    let mut first = Vec::new();
    BufReader::new(opened.take(LONGEST_FIRST_LINE)).read_until(b'\n', &mut first)?;
    let described: About = serde_json::from_slice(&first)?;
    let is_ours = described.format == FORMAT
        && file.file_name().and_then(|name| name.to_str()) == Some(&*file_name(&described.chat));
    if !is_ours {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(Kept {
        about: Arc::new(described),
        bytes: about.len(),
        file: file.to_owned(),
        used_at: about.modified()?,
    })
}

fn contents(file: &Path) -> io::Result<Vec<Arc<Prepared>>> {
    let mut lines = BufReader::new(File::open(file)?).lines();
    lines.next().transpose()?;
    lines
        .map(|line| Ok(Arc::new(serde_json::from_str(&line?)?)))
        .collect()
}
