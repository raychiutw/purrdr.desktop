use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use crate::workspaces::HOME;

const MANAGEMENT: &str = "file_management";
const UPLOADS: &str = "folder_upload";
const LARGE_UPLOADS: &str = "large_folder_upload";
const CONFLICTS: &str = "file_conflicts";
const WHOLE_UPLOADS: &str = "folder_upload_staging";
const FEATURES: [&str; 4] = [MANAGEMENT, UPLOADS, LARGE_UPLOADS, CONFLICTS];
const NAME_NOT_ALLOWED: &str = "name_not_allowed";
const PAGE: usize = 1000;
const UNTOLD: &str = "untold";

pub struct FakeFileManagement {
    records: Mutex<Records>,
}

#[derive(Clone, Default)]
struct Node {
    contents: Option<Vec<u8>>,
    claims: Option<u64>,
    modified_at: i64,
    is_link: bool,
}

struct Upload {
    path: String,
    size: usize,
    bytes: Vec<u8>,
    choice: Option<String>,
}

struct Records {
    lacks: Vec<&'static str>,
    roots: Vec<(String, bool)>,
    nodes: BTreeMap<String, Node>,
    refusals: BTreeMap<String, &'static str>,
    too_large: BTreeMap<String, u64>,
    keeps: BTreeMap<String, (Vec<String>, bool)>,
    takes_whole_folders: bool,
    page: usize,
    uploads: BTreeMap<String, Upload>,
    replacing: BTreeMap<String, (String, String)>,
}

impl Default for FakeFileManagement {
    fn default() -> Self {
        let folder = Node::default();
        Self {
            records: Mutex::new(Records {
                lacks: Vec::new(),
                roots: vec![(HOME.into(), true)],
                nodes: BTreeMap::from([(HOME.into(), folder)]),
                refusals: BTreeMap::new(),
                too_large: BTreeMap::new(),
                keeps: BTreeMap::new(),
                takes_whole_folders: false,
                page: PAGE,
                uploads: BTreeMap::new(),
                replacing: BTreeMap::new(),
            }),
        }
    }
}

type Refusal = &'static str;

impl FakeFileManagement {
    pub fn lacks(&self, feature: &'static str) {
        self.records().lacks.push(feature);
    }

    pub fn is_too_old(&self) {
        self.records().lacks.extend(FEATURES);
    }

    pub fn cannot_choose_same_names(&self) {
        self.lacks(CONFLICTS);
    }

    pub fn allows(&self, path: &str) {
        self.has_folder(path);
        self.records().roots.push((path.into(), false));
    }

    pub fn allows_nothing(&self) {
        self.records().roots.clear();
    }

    pub fn has_folder(&self, path: &str) {
        self.records().put(path, Node::default());
    }

    pub fn has_file(&self, path: &str, contents: impl AsRef<[u8]>) {
        let contents = Some(contents.as_ref().to_vec());
        self.records().put(
            path,
            Node {
                contents,
                ..Node::default()
            },
        );
    }

    pub fn has_large_file(&self, path: &str, size: u64) {
        self.has_file(path, "");
        self.change(path, |node| node.claims = Some(size));
    }

    pub fn was_changed_at(&self, path: &str, modified_at: i64) {
        self.change(path, |node| node.modified_at = modified_at);
    }

    pub fn is_a_link(&self, path: &str) {
        self.change(path, |node| node.is_link = true);
    }

    pub fn loses(&self, path: &str) {
        self.records().remove(path);
    }

    pub fn refuses(&self, path: &str, code: &'static str) {
        self.records().refusals.insert(path.into(), code);
    }

    pub fn deletes_all_but(&self, folder: &str, kept: &[&str], tells_the_rest: bool) {
        let kept = kept.iter().map(|path| (*path).to_owned()).collect();
        let keeps = &mut self.records().keeps;
        keeps.insert(folder.into(), (kept, tells_the_rest));
    }

    pub fn deletes_everything(&self) {
        self.records().keeps.clear();
    }

    pub fn is_too_large(&self, path: &str, size: u64) {
        self.records().too_large.insert(path.into(), size);
    }

    pub fn does_not_allow_the_name(&self, path: &str) {
        self.refuses(path, NAME_NOT_ALLOWED);
    }

    pub fn takes_whole_folders(&self) {
        self.records().takes_whole_folders = true;
    }

    pub fn says_nothing_about(&self, path: &str) {
        self.refuses(path, UNTOLD);
    }

    pub fn accepts(&self, path: &str) {
        self.records().refusals.remove(path);
    }

    pub fn lists_at_once(&self, page: usize) {
        self.records().page = page;
    }

    pub fn contents(&self, path: &str) -> Option<String> {
        let records = self.records();
        let contents = records.nodes.get(path)?.contents.clone()?;
        String::from_utf8(contents).ok()
    }

    pub fn has(&self, path: &str) -> bool {
        self.records().nodes.contains_key(path)
    }

    pub fn names_in(&self, folder: &str) -> Vec<String> {
        let records = self.records();
        let names = records.children(folder);
        names.into_iter().map(|(name, _)| name).collect()
    }

    fn change(&self, path: &str, change: impl FnOnce(&mut Node)) {
        change(self.records().nodes.get_mut(path).expect("檔案"));
    }

    fn records(&self) -> MutexGuard<'_, Records> {
        self.records.lock().expect("檔案紀錄")
    }

    pub(crate) fn features(&self) -> Vec<&'static str> {
        let records = self.records();
        let has = |feature: &&str| !records.lacks.contains(feature);
        let whole = records.takes_whole_folders.then_some(WHOLE_UPLOADS);
        FEATURES.into_iter().filter(has).chain(whole).collect()
    }

    pub(crate) fn is_cut_off(&self) {
        let mut records = self.records();
        records.uploads.clear();
        for staged in std::mem::take(&mut records.replacing).into_keys() {
            records.remove(&staged);
        }
    }

    pub(crate) fn answer(&self, asked: &Value) -> Option<Vec<Value>> {
        let kind = asked["type"].as_str()?;
        if !kind.starts_with("files.") && !kind.starts_with("folder.") {
            return None;
        }
        let size = {
            let records = self.records();
            records
                .too_large
                .get(asked["path"].as_str().unwrap_or_default())
                .copied()
        };
        let answered = match size {
            Some(_) => Err("files_too_large"),
            None => self.records().answer(kind, asked),
        };
        let mut answer = match answered {
            Ok(mut answer) => {
                answer["type"] = format!("{kind}.result").into();
                answer
            }
            Err(NAME_NOT_ALLOWED) => json!({
                "type": "error", "code": "invalid_message", "reason": NAME_NOT_ALLOWED,
                "message": "?",
            }),
            Err(code) => json!({"type": "error", "code": code, "message": "?"}),
        };
        if let Some(size) = size {
            answer["file_size"] = size.into();
        }
        answer["request_id"] = asked["request_id"].clone();
        Some(vec![answer])
    }
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn paths(asked: &Value) -> Vec<String> {
    let paths = asked["paths"].as_array().into_iter().flatten();
    paths.map(text).collect()
}

fn split(path: &str) -> (&str, &str) {
    let (folder, name) = path.rsplit_once('/').expect("完整路徑");
    (if folder.is_empty() { "/" } else { folder }, name)
}

fn numbered(name: &str, number: u32) -> String {
    match name.rfind('.') {
        Some(dot) if dot > 0 => format!("{} ({number}){}", &name[..dot], &name[dot..]),
        _ => format!("{name} ({number})"),
    }
}

fn version(contents: &[u8]) -> String {
    format!("v:{}", STANDARD.encode(contents))
}

enum Landing {
    At(String, Option<&'static str>),
    Skipped,
}

impl Records {
    fn put(&mut self, path: &str, node: Node) {
        let (mut folder, _) = split(path);
        while folder != "/" && !self.nodes.contains_key(folder) {
            self.nodes.insert(folder.into(), Node::default());
            folder = split(folder).0;
        }
        self.nodes.insert(path.into(), node);
    }

    fn deletes_part_of(&mut self, folder: &str, kept: &[String], tells_the_rest: bool) -> Value {
        let below = format!("{folder}/");
        let (mut gone, mut left) = ([0, 0], [0, 0]);
        self.nodes.retain(|path, node| {
            if !path.starts_with(&below) {
                return true;
            }
            let holds = format!("{path}/");
            let stays = kept
                .iter()
                .any(|kept| kept == path || kept.starts_with(&holds));
            let counted = if stays { &mut left } else { &mut gone };
            counted[usize::from(node.contents.is_none())] += 1;
            stays
        });
        let mut result = json!({
            "ok": false, "error_code": "files_in_use",
            "deleted": {"files": gone[0], "directories": gone[1]},
        });
        if tells_the_rest {
            result["remaining"] = json!({"files": left[0], "directories": left[1]});
        }
        result
    }

    fn remove(&mut self, path: &str) {
        let below = format!("{path}/");
        self.nodes
            .retain(|kept, _| kept != path && !kept.starts_with(&below));
    }

    fn children(&self, folder: &str) -> Vec<(String, Node)> {
        let below = format!("{}/", folder.trim_end_matches('/'));
        let inside = self.nodes.iter().filter_map(|(path, node)| {
            let name = path.strip_prefix(&below)?;
            (!name.is_empty() && !name.contains('/')).then(|| (name.to_owned(), node.clone()))
        });
        inside.collect()
    }

    fn may_reach(&self, path: &str) -> Result<(), Refusal> {
        let is_allowed = self.roots.iter().any(|(root, _)| {
            path == root || path.starts_with(&format!("{}/", root.trim_end_matches('/')))
        });
        if !is_allowed {
            return Err("files_out_of_scope");
        }
        match self.refusals.get(path) {
            Some(code) => Err(code),
            None => Ok(()),
        }
    }

    fn found(&self, path: &str) -> Result<&Node, Refusal> {
        self.may_reach(path)?;
        self.nodes.get(path).ok_or("files_not_found")
    }

    fn file(&self, path: &str) -> Result<&[u8], Refusal> {
        let node = self.found(path)?;
        node.contents.as_deref().ok_or("files_not_file")
    }

    fn folder(&self, path: &str) -> Result<(), Refusal> {
        match self.found(path)?.contents {
            Some(_) => Err("files_not_directory"),
            None => Ok(()),
        }
    }

    fn is_root(&self, path: &str) -> bool {
        self.roots.iter().any(|(root, _)| root == path)
    }

    fn lands(
        &mut self,
        path: &str,
        is_folder: bool,
        choice: Option<&str>,
    ) -> Result<Landing, Refusal> {
        let Some(there) = self.nodes.get(path) else {
            return Ok(Landing::At(path.to_owned(), None));
        };
        let same_kind = there.contents.is_none() == is_folder;
        match choice {
            Some("replace") if !same_kind => Err("files_kind_mismatch"),
            Some("replace") => Ok(Landing::At(path.to_owned(), Some("replaced"))),
            Some("keep_both") => {
                let (folder, name) = split(path);
                let mut paths = (1..).map(|number| format!("{folder}/{}", numbered(name, number)));
                let path = paths.find(|path| !self.nodes.contains_key(path));
                Ok(Landing::At(path.expect("沒用過的名稱"), Some("kept_both")))
            }
            Some("skip") => Ok(Landing::Skipped),
            _ => Err("files_already_exists"),
        }
    }

    fn takes(&mut self, from: &str, to: &str, keeps: bool) {
        let below = format!("{from}/");
        let moved: Vec<_> = self
            .nodes
            .iter()
            .filter(|(path, _)| *path == from || path.starts_with(&below))
            .map(|(path, node)| (format!("{to}{}", &path[from.len()..]), node.clone()))
            .collect();
        if from != to {
            self.remove(to);
        }
        if !keeps {
            self.remove(from);
        }
        self.nodes.extend(moved);
    }

    fn place(
        &mut self,
        from: &str,
        folder: &str,
        keeps: bool,
        choice: Option<&str>,
    ) -> Result<Value, Refusal> {
        if self.is_root(from) || folder == from || folder.starts_with(&format!("{from}/")) {
            return Err("files_out_of_scope");
        }
        let is_folder = self.found(from)?.contents.is_none();
        self.folder(folder)?;
        let to = format!("{}/{}", folder.trim_end_matches('/'), split(from).1);
        Ok(match self.lands(&to, is_folder, choice)? {
            Landing::Skipped => json!({"conflict": "skipped"}),
            Landing::At(to, conflict) => {
                self.takes(from, &to, keeps);
                let mut placed = json!({"destination_path": to});
                if let Some(conflict) = conflict {
                    placed["conflict"] = conflict.into();
                }
                placed
            }
        })
    }

    fn each(
        &mut self,
        asked: &Value,
        mut act: impl FnMut(&mut Self, &str) -> Result<Value, Refusal>,
    ) -> Value {
        let results: Vec<Value> = paths(asked)
            .iter()
            .filter_map(|path| {
                let mut result = match act(self, path) {
                    Ok(mut result) => {
                        if result["ok"].is_null() {
                            result["ok"] = true.into();
                        }
                        result
                    }
                    Err(UNTOLD) => return None,
                    Err(code) => json!({"ok": false, "error_code": code}),
                };
                result["path"] = path.as_str().into();
                Some(result)
            })
            .collect();
        json!({"results": results})
    }

    fn list(&self, asked: &Value) -> Result<Value, Refusal> {
        let path = text(&asked["path"]);
        self.folder(&path)?;
        let from: usize = text(&asked["cursor"]).parse().unwrap_or_default();
        let mut inside = self.children(&path);
        inside.sort_by_key(|(name, _)| name.to_lowercase());
        let entries: Vec<Value> = inside
            .iter()
            .skip(from)
            .take(self.page)
            .map(|(name, node)| {
                let mut entry = json!({
                    "name": name, "is_directory": node.contents.is_none(),
                    "modified_at": node.modified_at,
                });
                if let Some(contents) = &node.contents {
                    entry["size"] = node.claims.unwrap_or(contents.len() as u64).into();
                }
                if node.is_link {
                    entry["is_symlink"] = true.into();
                }
                entry
            })
            .collect();
        let mut listed = json!({"path": path, "entries": entries});
        if from + self.page < inside.len() {
            listed["next_cursor"] = (from + self.page).to_string().into();
        }
        Ok(listed)
    }

    fn write(&mut self, asked: &Value) -> Result<Value, Refusal> {
        let path = text(&asked["path"]);
        self.may_reach(&path)?;
        let written = text(&asked["text"]);
        let now = match self.nodes.get(&path) {
            Some(node) => Some(version(node.contents.as_deref().ok_or("files_not_file")?)),
            None => None,
        };
        match (asked["expected_version"].as_str(), now) {
            (None, Some(_)) => return Err("files_already_exists"),
            (Some(_), None) => return Err("files_not_found"),
            (Some(expected), Some(now)) if expected != now => {
                return Ok(json!({
                    "path": path, "status": "version_mismatch", "version": now, "size": 0,
                }));
            }
            _ => {}
        }
        let contents = Some(written.clone().into_bytes());
        self.put(
            &path,
            Node {
                contents,
                ..Node::default()
            },
        );
        Ok(json!({
            "path": path, "status": "written", "version": version(written.as_bytes()),
            "size": written.len(),
        }))
    }

    fn download(&self, asked: &Value) -> Result<Value, Refusal> {
        let path = text(&asked["path"]);
        let contents = self.file(&path)?;
        let size = self.nodes[&path].claims.unwrap_or(contents.len() as u64);
        let number = |value: &Value| usize::try_from(value.as_u64().unwrap_or_default());
        let from = number(&asked["offset"]).unwrap_or_default();
        let length = number(&asked["length"]).unwrap_or_default();
        let from = from.min(contents.len());
        let to = (from + length).min(contents.len());
        Ok(json!({
            "path": path, "offset": from, "bytes": STANDARD.encode(&contents[from..to]),
            "size": size, "version": version(contents), "end_of_file": to == contents.len(),
        }))
    }

    fn start_upload(&mut self, asked: &Value) -> Result<Value, Refusal> {
        let folder = text(&asked["folder"]);
        self.folder(&folder)?;
        let path = format!("{}/{}", folder.trim_end_matches('/'), text(&asked["name"]));
        self.may_reach(&path)?;
        let choice = asked["on_conflict"].as_str().map(str::to_owned);
        let id = text(&asked["request_id"]);
        if choice.as_deref() == Some("skip") && self.nodes.contains_key(&path) {
            return Ok(json!({"upload_id": id, "conflict": "skipped"}));
        }
        let size = asked["size"].as_u64().unwrap_or_default();
        let upload = Upload {
            path,
            size: usize::try_from(size).unwrap_or_default(),
            bytes: Vec::new(),
            choice,
        };
        self.uploads.insert(id.clone(), upload);
        Ok(json!({"upload_id": id}))
    }

    fn upload(&mut self, asked: &Value) -> Result<Value, Refusal> {
        let id = text(&asked["upload_id"]);
        let mut upload = self.uploads.remove(&id).ok_or("invalid_message")?;
        if asked["offset"].as_u64() != Some(upload.bytes.len() as u64) {
            return Err("invalid_message");
        }
        let bytes = STANDARD.decode(text(&asked["bytes"])).unwrap_or_default();
        upload.bytes.extend(bytes);
        let received = upload.bytes.len();
        if received < upload.size {
            self.uploads.insert(id.clone(), upload);
            return Ok(json!({"upload_id": id, "received": received}));
        }
        let choice = upload.choice.as_deref().unwrap_or("keep_both");
        let landing = self.lands(&upload.path, false, Some(choice))?;
        let mut stored = json!({"upload_id": id, "received": received});
        match landing {
            Landing::Skipped => stored["conflict"] = "skipped".into(),
            Landing::At(path, conflict) => {
                let contents = Some(upload.bytes);
                self.put(
                    &path,
                    Node {
                        contents,
                        ..Node::default()
                    },
                );
                stored["path"] = path.into();
                match (&upload.choice, conflict) {
                    (Some(_), Some(conflict)) => stored["conflict"] = conflict.into(),
                    (None, Some(_)) => stored["renamed"] = true.into(),
                    _ => {}
                }
            }
        }
        Ok(stored)
    }

    fn answer(&mut self, kind: &str, asked: &Value) -> Result<Value, Refusal> {
        let path = text(&asked["path"]);
        let choice = asked["on_conflict"].as_str();
        match kind {
            "files.roots" => {
                let roots = self.roots.iter();
                let roots: Vec<_> = roots
                    .map(|(path, is_default)| json!({"path": path, "is_default": is_default}))
                    .collect();
                Ok(json!({
                    "roots": roots, "add_command_example": "purrdr file-roots add ~/designs",
                    "limits": {
                        "list_page_size": self.page, "download_chunk_bytes": 262_144,
                        "text_maximum_bytes": 1_048_576, "file_maximum_bytes": 209_715_200,
                    },
                }))
            }
            "files.list" => self.list(asked),
            "files.download" => self.download(asked),
            "files.mkdir" => {
                self.folder(split(&path).0)?;
                self.may_reach(&path)?;
                if self.nodes.contains_key(&path) {
                    return Err("files_already_exists");
                }
                self.put(&path, Node::default());
                Ok(json!({"path": path}))
            }
            "files.rename" => {
                let is_folder = self.found(&path)?.contents.is_none();
                if self.is_root(&path) {
                    return Err("files_out_of_scope");
                }
                let to = format!("{}/{}", split(&path).0, text(&asked["new_name"]));
                Ok(match self.lands(&to, is_folder, choice)? {
                    Landing::Skipped => {
                        json!({"path": path, "new_path": path, "conflict": "skipped"})
                    }
                    Landing::At(to, conflict) => {
                        self.takes(&path, &to, false);
                        let mut renamed = json!({"path": path, "new_path": to});
                        if let Some(conflict) = conflict {
                            renamed["conflict"] = conflict.into();
                        }
                        renamed
                    }
                })
            }
            "files.move" | "files.copy" => {
                let folder = text(&asked["destination_directory"]);
                let keeps = kind == "files.copy";
                Ok(self.each(asked, |files, path| {
                    files.place(path, &folder, keeps, choice)
                }))
            }
            "files.delete" if asked["dry_run"] == true => Ok(self.each(asked, |files, path| {
                let is_file = |node: &Node| node.contents.is_some();
                if files.nodes.get(path).is_some_and(is_file) {
                    return Ok(json!({"files": 1, "directories": 0}));
                }
                files.found(path)?;
                let below = format!("{path}/");
                let inside = files.nodes.iter();
                let inside = inside.filter(|(path, _)| path.starts_with(&below));
                let (inside_files, folders): (Vec<_>, Vec<_>) =
                    inside.partition(|(_, node)| node.contents.is_some());
                Ok(json!({
                    "files": inside_files.len(),
                    "directories": folders.len(),
                }))
            })),
            "files.delete" => Ok(self.each(asked, |files, path| {
                files.found(path)?;
                if files.is_root(path) {
                    return Err("files_out_of_scope");
                }
                if let Some((kept, tells_the_rest)) = files.keeps.get(path).cloned() {
                    return Ok(files.deletes_part_of(path, &kept, tells_the_rest));
                }
                files.remove(path);
                Ok(json!({}))
            })),
            "files.text.read" => {
                let contents = self.file(&path)?;
                if contents.len() > 1 << 20 {
                    return Err("files_too_large");
                }
                let read = std::str::from_utf8(contents).map_err(|_| "files_not_utf8")?;
                Ok(json!({
                    "path": path, "text": read, "version": version(contents),
                    "size": contents.len(),
                }))
            }
            "files.text.write" => self.write(asked),
            "folder.upload.start" => self.start_upload(asked),
            "folder.upload.chunk" => self.upload(asked),
            "folder.replace.start" => {
                let folder = text(&asked["folder"]);
                self.folder(&folder)?;
                let staged = format!("{folder}/.purrdr-staged-{}", self.replacing.len());
                self.put(&staged, Node::default());
                let to = format!("{folder}/{}", text(&asked["name"]));
                let choice = choice.unwrap_or("replace").to_owned();
                self.replacing.insert(staged.clone(), (to, choice));
                Ok(json!({"path": staged}))
            }
            "folder.replace.finish" => {
                let (to, choice) = self.replacing.remove(&path).ok_or("files_not_found")?;
                let (to, conflict) = match self.lands(&to, true, Some(&choice))? {
                    Landing::At(to, conflict) => (to, conflict),
                    Landing::Skipped => {
                        self.remove(&path);
                        return Ok(json!({"path": to, "conflict": "skipped"}));
                    }
                };
                self.takes(&path, &to, false);
                let mut finished = json!({"path": to});
                if let Some(conflict) = conflict {
                    finished["conflict"] = conflict.into();
                }
                Ok(finished)
            }
            _ => Err("invalid_message"),
        }
    }
}
