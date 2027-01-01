use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::sync::Arc;

use purrdr_relay_client::MoreFolderContents;

use crate::chats::in_words;
use crate::file_paths::{folder_of, inside, is_within};
use crate::folder_reading::{FolderPage, FolderRead, FolderReading, ToReadFolder};
use crate::{FileItem, FilesTrouble, Language, Step, Typed};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FileOrder {
    #[default]
    Name,
    Modified,
    Size,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FileSort {
    pub by: FileOrder,
    pub descending: bool,
}

impl FileSort {
    pub fn by(by: FileOrder) -> Self {
        Self {
            by,
            descending: by != FileOrder::Name,
        }
    }

    pub fn chosen_again(self, by: FileOrder) -> Self {
        if self.by == by {
            Self {
                by,
                descending: !self.descending,
            }
        } else {
            Self::by(by)
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum FileSelect {
    Only(String),
    Toggle(String),
    Extend(String),
    Step { step: Step, extends: bool },
    Edge { step: Step, extends: bool },
    Named(Typed),
    All,
    Nothing,
}

#[derive(Default)]
pub(crate) struct Browsing {
    pub folder: Option<String>,
    back: Vec<String>,
    forward: Vec<String>,
    entries: Vec<FileItem>,
    more: Option<MoreFolderContents>,
    reading: Option<FolderReading>,
    is_read: bool,
    pub trouble: Option<FilesTrouble>,
    pub items: Arc<Vec<FileItem>>,
    is_stale: bool,
    language: Option<Language>,
    pub sort: FileSort,
    pub search: String,
    pub selected: BTreeSet<String>,
    pub at: Option<String>,
    anchor: Option<String>,
    to_select: BTreeSet<String>,
}

impl Browsing {
    pub fn go(&mut self, to: String) {
        if self.folder.as_ref() == Some(&to) {
            return self.reload();
        }
        self.back.extend(self.folder.clone());
        self.forward.clear();
        self.enter(to);
    }

    pub fn go_back(&mut self) {
        if let Some(to) = self.back.pop() {
            self.forward.extend(self.folder.clone());
            self.enter(to);
        }
    }

    pub fn go_forward(&mut self) {
        if let Some(to) = self.forward.pop() {
            self.back.extend(self.folder.clone());
            self.enter(to);
        }
    }

    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    fn enter(&mut self, to: String) {
        let left = self.folder.replace(to.clone());
        self.to_select = left
            .filter(|left| *left != to && is_within(left, &to))
            .map(|left| inside(&to, first_below(&left, &to)))
            .into_iter()
            .collect();
        self.entries.clear();
        self.more = None;
        self.is_read = false;
        self.is_stale = true;
        self.trouble = None;
        self.search.clear();
        self.selected.clear();
        self.at = None;
        self.anchor = None;
        self.reading = Some(FolderReading::new(&to, 0));
    }

    pub fn select_when_read(&mut self, paths: impl IntoIterator<Item = String>) {
        self.to_select = paths.into_iter().collect();
    }

    pub fn reload(&mut self) {
        if let Some(folder) = &self.folder {
            self.reading = Some(FolderReading::new(folder, self.entries.len()));
        }
    }

    pub fn reload_if_idle(&mut self) {
        if !self.is_loading() {
            self.reload();
        }
    }

    pub fn load_more(&mut self) {
        if self.reading.is_none()
            && let Some((folder, more)) = self.folder.as_ref().zip(self.more.clone())
        {
            self.trouble = None;
            self.reading = Some(FolderReading::more(folder, self.entries.clone(), more));
        }
    }

    pub fn is_loading(&self) -> bool {
        let is_more = self.reading.as_ref().is_some_and(FolderReading::is_more);
        self.reading.is_some() && !(is_more && self.is_read)
    }

    pub fn is_loading_more(&self) -> bool {
        self.reading.is_some() && !self.is_loading()
    }

    fn needs_all(&self) -> bool {
        self.sort != FileSort::default() || !self.search.trim().is_empty()
    }

    pub fn is_loading_rest(&self) -> bool {
        self.needs_all() && self.has_more() && self.reading.is_some()
    }

    pub fn is_read(&self) -> bool {
        self.is_read
    }

    pub fn has_more(&self) -> bool {
        self.more.is_some()
    }

    pub fn total(&self) -> usize {
        self.entries.len()
    }

    pub fn ask(&mut self, tickets: &mut u64) -> Option<(u64, ToReadFolder)> {
        if self.needs_all() && self.trouble.is_none() {
            self.load_more();
        }
        self.reading.as_mut()?.ask(tickets)
    }

    pub fn is_waiting_for(&self, ticket: u64) -> bool {
        let reading = self.reading.as_ref();
        reading.is_some_and(|reading| reading.is_waiting_for(ticket))
    }

    pub fn hear(&mut self, page: FolderPage) {
        let Some(reading) = &mut self.reading else {
            return;
        };
        match reading.hear(page) {
            FolderRead::GoesOn => {}
            FolderRead::Done(entries, more) => {
                self.reading = None;
                self.entries = entries;
                self.more = more;
                self.is_read = true;
                self.is_stale = true;
                self.trouble = None;
            }
            FolderRead::Failed(trouble) => {
                self.reading = None;
                self.trouble = Some(trouble);
                let is_lost = matches!(
                    trouble,
                    FilesTrouble::Gone
                        | FilesTrouble::NotAllowed
                        | FilesTrouble::AccessDenied
                        | FilesTrouble::NotAFolder
                );
                if is_lost {
                    self.entries.clear();
                    self.more = None;
                    self.is_read = false;
                    self.is_stale = true;
                }
            }
        }
    }

    pub fn arrange(&mut self, language: Language) {
        if !self.is_stale && self.language == Some(language) {
            return;
        }
        self.is_stale = false;
        self.language = Some(language);
        let items = arranged(&self.entries, self.sort, &self.search, language);
        self.items = Arc::new(items);
        let is_there = |path: &String| self.items.iter().any(|item| item.path == *path);
        self.selected.retain(|path| is_there(path));
        self.at.take_if(|path| !is_there(path));
        self.anchor.take_if(|path| !is_there(path));
        if self.is_read {
            let to_select = std::mem::take(&mut self.to_select);
            let to_select: BTreeSet<_> = to_select.into_iter().filter(is_there).collect();
            if let Some(first) = to_select.first() {
                self.at = Some(first.clone());
                self.anchor.clone_from(&self.at);
                self.selected = to_select;
            }
        }
    }

    pub fn sort(&mut self, sort: FileSort) {
        self.sort = sort;
        self.is_stale = true;
    }

    pub fn search(&mut self, search: String) {
        self.search = search;
        self.is_stale = true;
    }

    pub fn item(&self, path: &str) -> Option<&FileItem> {
        self.items.iter().find(|item| item.path == path)
    }

    pub fn selected_items(&self) -> Vec<FileItem> {
        let items = self.items.iter();
        items
            .filter(|item| self.selected.contains(&item.path))
            .cloned()
            .collect()
    }

    pub fn has_named(&self, name: &str) -> bool {
        self.entries.iter().any(|entry| entry.name == name)
    }

    pub fn select(&mut self, select: FileSelect) {
        match select {
            FileSelect::Only(path) => self.select_only(path),
            FileSelect::Toggle(path) => {
                if self.item(&path).is_none() {
                    return;
                }
                if !self.selected.remove(&path) {
                    self.selected.insert(path.clone());
                }
                self.at = Some(path.clone());
                self.anchor = Some(path);
            }
            FileSelect::Extend(path) => self.extend_to(path),
            FileSelect::Step { step, extends } => {
                let last = self.items.len().checked_sub(1);
                let at = self.at.as_ref().and_then(|at| self.place(at));
                let next = match (step, at, last) {
                    (_, _, None) => return,
                    (Step::Next, None, _) => 0,
                    (Step::Previous, None, Some(last)) => last,
                    (Step::Next, Some(at), Some(last)) => (at + 1).min(last),
                    (Step::Previous, Some(at), _) => at.saturating_sub(1),
                };
                self.select_at(next, extends);
            }
            FileSelect::Edge { step, extends } => {
                if let Some(last) = self.items.len().checked_sub(1) {
                    let edge = if step == Step::Next { last } else { 0 };
                    self.select_at(edge, extends);
                }
            }
            FileSelect::Named(start) => {
                let start = start.text().to_lowercase();
                let mut items = self.items.iter();
                let item = items.find(|item| item.name.to_lowercase().starts_with(&start));
                if let Some(path) = item.map(|item| item.path.clone()) {
                    self.select_only(path);
                }
            }
            FileSelect::All => {
                self.selected = self.items.iter().map(|item| item.path.clone()).collect();
            }
            FileSelect::Nothing => {
                self.selected.clear();
                self.at = None;
                self.anchor = None;
            }
        }
    }

    fn place(&self, path: &str) -> Option<usize> {
        self.items.iter().position(|item| item.path == path)
    }

    fn select_at(&mut self, place: usize, extends: bool) {
        let path = self.items[place].path.clone();
        if extends {
            self.extend_to(path);
        } else {
            self.select_only(path);
        }
    }

    fn select_only(&mut self, path: String) {
        if self.item(&path).is_some() {
            self.selected = BTreeSet::from([path.clone()]);
            self.at = Some(path.clone());
            self.anchor = Some(path);
        }
    }

    fn extend_to(&mut self, path: String) {
        let Some(to) = self.place(&path) else { return };
        let from = self.anchor.as_ref().and_then(|anchor| self.place(anchor));
        let from = from.unwrap_or(0);
        let between = &self.items[from.min(to)..=from.max(to)];
        self.selected = between.iter().map(|item| item.path.clone()).collect();
        self.anchor = Some(self.items[from].path.clone());
        self.at = Some(path);
    }
}

fn first_below<'a>(path: &'a str, folder: &str) -> &'a str {
    let mut at = path;
    while folder_of(at) != folder && folder_of(at) != at {
        at = folder_of(at);
    }
    crate::file_paths::name_of(at)
}

fn arranged(
    entries: &[FileItem],
    sort: FileSort,
    search: &str,
    language: Language,
) -> Vec<FileItem> {
    let search = search.trim().to_lowercase();
    let is_found = |item: &&FileItem| item.name.to_lowercase().contains(&search);
    let mut items: Vec<_> = entries.iter().filter(is_found).cloned().collect();
    let words = in_words(language);
    let by_name = |one: &FileItem, other: &FileItem| {
        let order = words.compare(&one.name, &other.name);
        order.then_with(|| one.name.cmp(&other.name))
    };
    let turned = |order: Ordering| {
        if sort.descending {
            order.reverse()
        } else {
            order
        }
    };
    let known_first = |one: bool, other: bool| other.cmp(&one);
    items.sort_by(|one, other| match sort.by {
        FileOrder::Name => {
            known_first(one.is_folder, other.is_folder).then_with(|| turned(by_name(one, other)))
        }
        FileOrder::Modified => known_first(one.modified_at.is_some(), other.modified_at.is_some())
            .then_with(|| turned(one.modified_at.cmp(&other.modified_at)))
            .then_with(|| by_name(one, other)),
        FileOrder::Size => known_first(one.size.is_some(), other.size.is_some())
            .then_with(|| turned(one.size.cmp(&other.size)))
            .then_with(|| by_name(one, other)),
    });
    items
}
