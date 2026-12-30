use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;

use jiff::Timestamp;
use purrdr_relay_client::SameName;

use crate::FileItem;
use crate::file_changes::ToChange;
use crate::file_paths::{inside, name_of, unused};
use crate::folder_reading::{FolderPage, FolderRead, FolderReading, ToReadFolder};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Placement {
    Upload,
    Move,
    Copy,
    Rename,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileFacts {
    pub size: Option<u64>,
    pub modified_at: Option<Timestamp>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SameNameQuestion {
    pub placement: Placement,
    pub name: String,
    pub folder: String,
    pub is_folder: bool,
    pub inside: Option<u64>,
    pub others: usize,
    pub can_replace: bool,
    pub can_skip: bool,
    pub needs_update: bool,
    pub kept_as: String,
    pub there: FileFacts,
    pub coming: FileFacts,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Source {
    Host(String),
    Here(PathBuf),
}

#[derive(Clone)]
pub(crate) struct ToPlace {
    pub source: Source,
    pub name: String,
    pub is_folder: bool,
    pub size: u64,
    pub modified_at: Option<Timestamp>,
    pub choice: Option<SameName>,
}

struct Clash {
    place: usize,
    is_folder: bool,
    there: FileFacts,
}

enum Stage {
    Looking(FolderReading),
    Choosing(VecDeque<Clash>, Vec<String>),
}

pub(crate) struct Placing {
    pub placement: Placement,
    pub into: String,
    pub items: Vec<ToPlace>,
    can_choose: bool,
    stage: Stage,
    counts: HashMap<String, Option<u64>>,
    counting: Option<(u64, String)>,
    is_answered: bool,
}

impl Placing {
    pub fn new(placement: Placement, into: &str, items: Vec<ToPlace>, can_choose: bool) -> Self {
        Self {
            placement,
            into: into.to_owned(),
            items,
            can_choose,
            stage: Stage::Looking(FolderReading::whole(into)),
            counts: HashMap::new(),
            counting: None,
            is_answered: false,
        }
    }

    pub fn known(
        placement: Placement,
        into: &str,
        items: Vec<ToPlace>,
        can_choose: bool,
        there: &[FileItem],
    ) -> Self {
        let mut placing = Self::new(placement, into, items, can_choose);
        placing.compare(there);
        placing
    }

    pub fn ask(&mut self, tickets: &mut u64) -> Option<(u64, ToReadFolder)> {
        match &mut self.stage {
            Stage::Looking(reading) => reading.ask(tickets),
            Stage::Choosing(..) => None,
        }
    }

    pub fn is_waiting_for(&self, ticket: u64) -> bool {
        matches!(&self.stage, Stage::Looking(reading) if reading.is_waiting_for(ticket))
    }

    pub fn hear(&mut self, page: FolderPage) -> Result<(), crate::FilesTrouble> {
        let Stage::Looking(reading) = &mut self.stage else {
            return Ok(());
        };
        match reading.hear(page) {
            FolderRead::GoesOn => Ok(()),
            FolderRead::Done(there, _) => {
                self.compare(&there);
                Ok(())
            }
            FolderRead::Failed(trouble) => Err(trouble),
        }
    }

    fn compare(&mut self, there: &[FileItem]) {
        let mut clashes = VecDeque::new();
        let can_ask = self.can_choose || self.placement == Placement::Upload;
        for (place, item) in self.items.iter_mut().enumerate() {
            let Some(same) = there.iter().find(|there| name_of(&there.path) == item.name) else {
                continue;
            };
            if item.source == Source::Host(same.path.clone()) {
                item.choice = self.can_choose.then_some(SameName::KeepBoth);
                continue;
            }
            if !can_ask {
                continue;
            }
            clashes.push_back(Clash {
                place,
                is_folder: same.is_folder,
                there: FileFacts {
                    size: same.size,
                    modified_at: same.modified_at,
                },
            });
        }
        let taken = there
            .iter()
            .map(|there| name_of(&there.path).to_owned())
            .collect();
        self.stage = Stage::Choosing(clashes, taken);
    }

    pub fn is_settled(&self) -> bool {
        matches!(&self.stage, Stage::Choosing(clashes, _) if clashes.is_empty())
    }

    pub fn waits_to_be_sent(&self) -> bool {
        self.is_answered
    }

    fn now(&self) -> Option<(&Clash, &ToPlace, usize, &[String])> {
        let Stage::Choosing(clashes, taken) = &self.stage else {
            return None;
        };
        let clash = clashes.front()?;
        Some((clash, &self.items[clash.place], clashes.len() - 1, taken))
    }

    pub fn wants_count(&mut self, tickets: &mut u64) -> Option<(u64, String)> {
        let (clash, item, ..) = self.now()?;
        let path = inside(&self.into, &item.name);
        let is_wanted = clash.is_folder && item.is_folder && self.can_choose;
        if !is_wanted || self.counting.is_some() || self.counts.contains_key(&path) {
            return None;
        }
        *tickets += 1;
        self.counting = Some((*tickets, path));
        self.counting.clone()
    }

    pub fn counted(&mut self, ticket: u64, count: Option<u64>) -> bool {
        let Some((_, path)) = self.counting.take_if(|(asked, _)| *asked == ticket) else {
            return false;
        };
        self.counts.insert(path, count);
        true
    }

    pub fn question(&self) -> Option<SameNameQuestion> {
        let (clash, item, others, taken) = self.now()?;
        let path = inside(&self.into, &item.name);
        Some(SameNameQuestion {
            placement: self.placement,
            name: item.name.clone(),
            folder: name_of(&self.into).to_owned(),
            is_folder: clash.is_folder,
            inside: self.counts.get(&path).copied().flatten(),
            others,
            can_replace: self.can_choose && clash.is_folder == item.is_folder,
            can_skip: self.can_choose && self.placement != Placement::Rename,
            needs_update: !self.can_choose,
            there: clash.there,
            coming: FileFacts {
                size: (!item.is_folder).then_some(item.size),
                modified_at: item.modified_at,
            },
            kept_as: unused(&item.name, |name| taken.iter().any(|taken| taken == name)),
        })
    }

    pub fn choose(&mut self, choice: SameName, for_the_rest: bool) {
        let is_offered = self.question().is_some_and(|question| match choice {
            SameName::Replace => question.can_replace,
            SameName::Skip => question.can_skip,
            SameName::KeepBoth => true,
        });
        let Stage::Choosing(clashes, _) = &mut self.stage else {
            return;
        };
        if !is_offered {
            return;
        }
        self.is_answered = true;
        let told = self.can_choose.then_some(choice);
        let mut settled = 0;
        let mut replaced: Vec<String> = Vec::new();
        clashes.retain(|clash| {
            let item = &mut self.items[clash.place];
            if replaced.contains(&item.name) {
                item.choice = Some(SameName::KeepBoth);
                return false;
            }
            let is_shown = settled == 0;
            let fits = choice != SameName::Replace || !(clash.is_folder || item.is_folder);
            if is_shown || for_the_rest && fits {
                item.choice = told;
                settled += 1;
                if choice == SameName::Replace {
                    replaced.push(item.name.clone());
                }
                return false;
            }
            true
        });
    }

    pub fn into_change(self) -> Option<ToChange> {
        let mut items = self.items;
        match self.placement {
            Placement::Upload => None,
            Placement::Rename => {
                let item = items.pop()?;
                let Source::Host(path) = item.source else {
                    return None;
                };
                Some(ToChange::Rename {
                    path,
                    name: item.name,
                    choice: item.choice,
                })
            }
            Placement::Move | Placement::Copy => Some(ToChange::Place {
                copies: self.placement == Placement::Copy,
                into: self.into,
                items,
            }),
        }
    }
}
