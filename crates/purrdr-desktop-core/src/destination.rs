use std::collections::{BTreeSet, HashMap};

use crate::file_paths::{folder_of, is_within, whole};
use crate::folder_reading::{FolderPage, FolderRead, FolderReading, ToReadFolder};
use crate::same_names::{Source, ToPlace};
use crate::{FileItem, FilesTrouble, FolderChoice, FolderName};

#[derive(Clone, PartialEq, Eq)]
pub struct DestinationFolder {
    pub path: String,
    pub name: FolderName,
    pub depth: usize,
    pub is_unfolded: bool,
    pub is_loading: bool,
    pub has_none_inside: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct DestinationPicker {
    pub copies: bool,
    pub count: usize,
    pub name: String,
    pub folders: Vec<DestinationFolder>,
    pub chosen: String,
    pub trouble: Option<FilesTrouble>,
    pub goes_into_itself: bool,
    pub can_choose: bool,
}

enum Inside {
    Reading(FolderReading, Vec<FileItem>),
    Known(Vec<FileItem>),
}

pub(crate) struct Picking {
    pub copies: bool,
    pub items: Vec<ToPlace>,
    pub chosen: String,
    from: String,
    unfolded: BTreeSet<String>,
    inside: HashMap<String, Inside>,
    pub trouble: Option<FilesTrouble>,
}

impl Picking {
    pub fn new(copies: bool, items: Vec<ToPlace>, trail: &[FolderChoice]) -> Self {
        let from = trail.last().map(|folder| folder.path.clone());
        let from = from.unwrap_or_default();
        let mut picking = Self {
            copies,
            items,
            chosen: from.clone(),
            from,
            unfolded: BTreeSet::new(),
            inside: HashMap::new(),
            trouble: None,
        };
        for folder in trail {
            picking.unfold(&folder.path, true);
        }
        picking
    }

    pub fn choose(&mut self, path: String) {
        self.chosen = path;
        self.trouble = None;
    }

    pub fn unfold(&mut self, path: &str, is_unfolded: bool) {
        if !is_unfolded {
            self.unfolded.remove(path);
            if is_within(&self.chosen, path) {
                path.clone_into(&mut self.chosen);
            }
        } else if self.unfolded.insert(path.to_owned()) {
            self.read(path);
        }
    }

    fn read(&mut self, path: &str) {
        let known = match self.inside.remove(path) {
            Some(Inside::Known(known) | Inside::Reading(_, known)) => known,
            None => Vec::new(),
        };
        let reading = Inside::Reading(FolderReading::whole(path), known);
        self.inside.insert(path.to_owned(), reading);
    }

    pub fn was_made(&mut self, path: String) {
        let above = folder_of(&path).to_owned();
        self.unfolded.insert(above.clone());
        self.read(&above);
        self.choose(path);
    }

    pub fn ask(&mut self, tickets: &mut u64) -> Vec<(u64, ToReadFolder)> {
        let readings = self.inside.values_mut();
        let asked = readings.filter_map(|inside| match inside {
            Inside::Reading(reading, _) => reading.ask(tickets),
            Inside::Known(_) => None,
        });
        asked.collect()
    }

    pub fn is_waiting_for(&self, ticket: u64) -> bool {
        self.inside.values().any(|inside| inside.waits_for(ticket))
    }

    pub fn hear(&mut self, ticket: u64, page: FolderPage) {
        let mut readings = self.inside.values_mut();
        let Some(inside) = readings.find(|inside| inside.waits_for(ticket)) else {
            return;
        };
        let Inside::Reading(reading, known) = inside else {
            return;
        };
        match reading.hear(page) {
            FolderRead::GoesOn => {}
            FolderRead::Done(mut there, _) => {
                there.retain(|item| item.is_folder);
                there.sort_by_key(|item| item.name.to_lowercase());
                *inside = Inside::Known(there);
            }
            FolderRead::Failed(trouble) => {
                *inside = Inside::Known(std::mem::take(known));
                self.trouble = Some(trouble);
            }
        }
    }

    fn goes_into_itself(&self) -> bool {
        self.items.iter().any(|item| {
            matches!(&item.source, Source::Host(path)
                if item.is_folder && is_within(&self.chosen, path))
        })
    }

    pub fn can_choose(&self) -> bool {
        let goes_nowhere = !self.copies && whole(&self.from) == whole(&self.chosen);
        self.trouble.is_none() && !goes_nowhere && !self.goes_into_itself()
    }

    pub fn shown(&self, roots: impl Iterator<Item = FolderChoice>) -> DestinationPicker {
        let mut folders = Vec::new();
        for root in roots {
            self.add(root, 0, &mut folders);
        }
        let first = self.items.first();
        DestinationPicker {
            copies: self.copies,
            count: self.items.len(),
            name: first.map(|item| item.name.clone()).unwrap_or_default(),
            folders,
            chosen: self.chosen.clone(),
            trouble: self.trouble,
            goes_into_itself: self.goes_into_itself(),
            can_choose: self.can_choose(),
        }
    }

    fn add(&self, folder: FolderChoice, depth: usize, shown: &mut Vec<DestinationFolder>) {
        let is_unfolded = self.unfolded.contains(&folder.path);
        let inside = self.inside.get(&folder.path);
        shown.push(DestinationFolder {
            path: folder.path.clone(),
            name: folder.name,
            depth,
            is_unfolded,
            is_loading: matches!(inside, Some(Inside::Reading(..))),
            has_none_inside: matches!(inside, Some(Inside::Known(known)) if known.is_empty()),
        });
        if let Some(Inside::Reading(_, known) | Inside::Known(known)) = inside
            && is_unfolded
        {
            for item in known {
                let folder = FolderChoice {
                    path: item.path.clone(),
                    name: FolderName::Named(item.name.clone()),
                };
                self.add(folder, depth + 1, shown);
            }
        }
    }
}

impl Inside {
    fn waits_for(&self, ticket: u64) -> bool {
        matches!(self, Self::Reading(reading, _) if reading.is_waiting_for(ticket))
    }
}
