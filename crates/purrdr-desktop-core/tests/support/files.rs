use std::path::PathBuf;

use purrdr_desktop_core::{
    Action, FileSelect, FilesAct, FilesQuestion, FilesWindow, HostId, SameNameQuestion, TooLarge,
    Typed,
};
use purrdr_desktop_testing::FakeFileManagement;

use super::Running;

pub const LEDGER: &str = "/home/ada/ledger";

impl Running {
    pub fn host_id(&self) -> HostId {
        self.state().hosts[0].id.clone()
    }

    pub fn managed_files(&self) -> &FakeFileManagement {
        self.computer.host.managed_files()
    }

    pub fn with_files(paths: &[&str]) -> Self {
        let mut running = Self::with_a_host();
        for path in paths {
            running
                .managed_files()
                .has_file(&format!("{LEDGER}/{path}"), *path);
        }
        running.apply(Action::OpenFiles(running.host_id()));
        running.on_files(FilesAct::Allow);
        running.on_files(FilesAct::Go(LEDGER.into()));
        running
    }

    pub fn on_files(&mut self, act: FilesAct) {
        self.apply(Action::OnFiles(self.host_id(), act));
    }

    pub fn window(&self) -> &FilesWindow {
        let host = self.host_id();
        self.state().files_window(&host).expect("檔案視窗")
    }

    pub fn listed(&self) -> Vec<&str> {
        let items = self.window().items.iter();
        items.map(|item| item.name.as_str()).collect()
    }

    pub fn select_file(&mut self, name: &str) {
        self.on_files(FilesAct::Select(FileSelect::Only(there(name))));
    }

    pub fn select_files(&mut self, names: &[&str]) {
        self.on_files(FilesAct::Select(FileSelect::Nothing));
        for name in names {
            self.on_files(FilesAct::Select(FileSelect::Toggle(there(name))));
        }
    }

    pub fn same_name(&self) -> &SameNameQuestion {
        match &self.window().question {
            Some(FilesQuestion::SameName(question)) => question,
            _ => panic!("應該問同名要怎麼處理"),
        }
    }

    pub fn too_large(&self) -> &TooLarge {
        match &self.window().question {
            Some(FilesQuestion::TooLarge(told)) => told,
            _ => panic!("應該說檔案太大"),
        }
    }

    pub fn on_this_computer(&self, name: &str, contents: impl AsRef<[u8]>) -> PathBuf {
        let folder = self.computer.folder().join("mine");
        std::fs::create_dir_all(&folder).expect("資料夾");
        let path = folder.join(name);
        std::fs::write(&path, contents).expect("檔案");
        path
    }

    pub fn upload(&mut self, from: Vec<PathBuf>) {
        self.on_files(FilesAct::Upload { from, into: None });
    }

    pub fn name_it(&mut self, name: &str) {
        self.on_files(FilesAct::Name(Typed::new(name)));
    }
}

pub fn there(name: &str) -> String {
    format!("{LEDGER}/{name}")
}
