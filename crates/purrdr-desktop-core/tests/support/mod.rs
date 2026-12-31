#![allow(dead_code)]

pub mod creating;
pub mod files;
pub mod writing;

use std::collections::VecDeque;
use std::fs;
use std::time::{Duration, SystemTime};

use jiff::ZonedDateTime;
use jiff::civil::time;
use purrdr_desktop_core::{
    Action, AddingHost, Chat, ChatKey, Content, Desktop, HostId, HostStatus, PairingFailure, State,
    Typed, Update, Updates,
};
use purrdr_desktop_testing::{Computer, FakeHost};

pub struct Running {
    pub computer: Computer,
    pub desktop: Desktop,
    updates: Updates,
    earlier: VecDeque<Update>,
}

pub fn noon() -> SystemTime {
    let noon = ZonedDateTime::now().with().time(time(12, 0, 0, 0)).build();
    let noon = noon.expect("中午").timestamp();
    noon.try_into().expect("時間")
}

pub fn opened_at_noon() -> Computer {
    let mut computer = Computer::new();
    computer.opens_at = Some(noon());
    computer
}

impl Running {
    pub fn new() -> Self {
        Self::on(Computer::new())
    }

    pub fn on(computer: Computer) -> Self {
        let mut desktop = computer.open("en-US");
        let updates = desktop.take_updates().expect("更新");
        let mut running = Self {
            computer,
            desktop,
            updates,
            earlier: VecDeque::new(),
        };
        running.settle();
        running
    }

    pub fn with_a_host() -> Self {
        Self::with_the_host_of(Computer::new())
    }

    pub fn with_the_host_of(computer: Computer) -> Self {
        let mut running = Self::on(computer);
        running.pair();
        running.computer.host.approve();
        running.settle();
        running.apply(Action::FinishAddingHost {
            name: "Studio Mac".into(),
        });
        running.apply(Action::TurnNotifications(false));
        assert_eq!(running.names(), ["Studio Mac"]);
        running
    }

    pub fn reopen(self) -> Self {
        drop(self.desktop);
        Self::on(self.computer)
    }

    pub fn reopen_holding_the_copy(self) -> (Self, Update) {
        drop(self.desktop);
        let mut desktop = self.computer.open("en-US");
        let mut updates = desktop.take_updates().expect("更新");
        let mut earlier = VecDeque::new();
        let copy = (0..1000).find_map(|_| {
            self.computer.settle();
            while let Some(update) = ready(&mut updates) {
                if update.brings_offline_copy() {
                    return Some(update);
                }
                earlier.push_back(update);
            }
            std::thread::sleep(Duration::from_millis(1));
            None
        });
        let running = Self {
            computer: self.computer,
            desktop,
            updates,
            earlier,
        };
        (running, copy.expect("離線內容"))
    }

    pub fn take_in_until(&mut self, is_there: impl Fn(&State) -> bool) {
        for _ in 0..1000 {
            if is_there(self.state()) {
                return;
            }
            if self.take_in_one() == 0 {
                self.computer.settle();
            }
        }
        panic!("一直沒有等到");
    }

    pub fn crashes(self) -> Computer {
        std::mem::forget(self.desktop);
        self.computer
    }

    pub fn apply(&mut self, action: Action) {
        self.desktop.apply(action);
        self.settle();
    }

    pub fn settle(&mut self) {
        self.computer.settle();
        self.take_in();
    }

    pub fn wait(&mut self, seconds: u64) {
        self.computer.wait(Duration::from_secs(seconds));
        self.take_in();
    }

    pub fn finish_retries(&mut self) {
        self.computer.finish_retries();
        self.take_in();
    }

    pub fn take_in(&mut self) {
        while let Some(update) = self.next_update() {
            self.desktop.receive(update);
            self.computer.settle();
        }
    }

    fn next_update(&mut self) -> Option<Update> {
        let earlier = self.earlier.pop_front();
        earlier.or_else(|| ready(&mut self.updates))
    }

    pub fn take_in_one(&mut self) -> usize {
        let Some(update) = self.next_update() else {
            return 0;
        };
        self.desktop.receive(update);
        1
    }

    pub fn pair(&mut self) {
        let link = self.computer.host.link();
        self.pair_with(&link);
    }

    pub fn pair_with(&mut self, link: &str) {
        self.apply(Action::AddHost);
        self.apply(Action::PairHost(Typed::new(link)));
    }

    pub fn adding(&self) -> Option<&AddingHost> {
        self.desktop.state().adding_host.as_ref()
    }

    pub fn shown_code(&self) -> Option<&str> {
        match self.adding() {
            Some(AddingHost::WaitingForApproval(code)) => Some(code.digits()),
            _ => None,
        }
    }

    pub fn failure(&self) -> PairingFailure {
        match self.adding() {
            Some(AddingHost::Failed { failure, .. }) => *failure,
            other => panic!("應該失敗:{other:?}"),
        }
    }

    pub fn add(&mut self, host: &FakeHost, name: &str) -> HostId {
        self.pair_with(&host.link());
        host.approve();
        self.settle();
        self.apply(Action::FinishAddingHost { name: name.into() });
        self.state().hosts.last().expect("主機").id.clone()
    }

    pub fn state(&self) -> &State {
        self.desktop.state()
    }

    pub fn chats(&self) -> Vec<&Chat> {
        self.state().listed_chats()
    }

    pub fn chat_names(&self) -> Vec<&str> {
        called(self.chats())
    }

    pub fn pinned_names(&self) -> Vec<&str> {
        called(self.state().pinned_chats())
    }

    pub fn key(&self, name: &str) -> ChatKey {
        let state = self.state();
        let mut chats = state.pinned_chats().into_iter().chain(state.listed_chats());
        let chat = chats.find(|chat| chat.name == name);
        chat.expect("聊天在列表裡").key.clone()
    }

    pub fn opened(&self) -> Option<&str> {
        match self.state().content() {
            Content::Chat(chat) => Some(&chat.name),
            _ => None,
        }
    }

    pub fn names(&self) -> Vec<&str> {
        let hosts = &self.desktop.state().hosts;
        hosts.iter().map(|host| host.name.as_str()).collect()
    }

    pub fn status(&self) -> HostStatus {
        self.desktop.state().hosts[0].status
    }

    pub fn remove_first(&mut self) {
        let host = self.desktop.state().hosts[0].id.clone();
        self.apply(Action::RemoveHost(host));
    }

    pub fn settings(&self) -> String {
        self.computer.wait(Duration::from_secs(1));
        fs::read_to_string(self.computer.settings_file()).unwrap_or_default()
    }
}

fn called(chats: Vec<&Chat>) -> Vec<&str> {
    chats.into_iter().map(|chat| chat.name.as_str()).collect()
}

fn ready(updates: &mut Updates) -> Option<Update> {
    use std::task::{Context, Poll, Waker};
    let next = std::pin::pin!(updates.next());
    match next.poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(update) => update,
        Poll::Pending => None,
    }
}
