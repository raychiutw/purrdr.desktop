use purrdr_desktop_core::{Action, ChatKey, Content, OutgoingId, OutgoingStatus, Typed};
use purrdr_desktop_testing::{FakeChat, FakeMessage};

use super::Running;

pub fn two_chats() -> [FakeChat; 2] {
    [
        FakeChat::new("t1", "Refund retries"),
        FakeChat::new("t2", "Release notes"),
    ]
}

pub fn talking() -> Running {
    let mut running = Running::with_a_host();
    let host = &running.computer.host;
    host.writes("t1", [FakeMessage::user("u1", "Why do refunds fail?")]);
    host.writes("t2", [FakeMessage::agent("n1", "Notes")]);
    host.shows(two_chats());
    running.settle();
    open(&mut running, "Refund retries");
    running
}

pub fn open(running: &mut Running, name: &str) {
    running.apply(Action::OpenChat(running.key(name)));
}

pub fn write(running: &mut Running, text: &str) {
    let chat = opened(running);
    running.apply(Action::Write(chat, Typed::new(text)));
}

pub fn send(running: &mut Running, text: &str) {
    write(running, text);
    let chat = opened(running);
    running.apply(Action::Send(chat));
}

pub fn opened(running: &Running) -> ChatKey {
    match running.state().content() {
        Content::Chat(chat) => chat.key.clone(),
        _ => panic!("沒有開著的聊天"),
    }
}

pub fn outgoing(running: &Running) -> Vec<(&str, OutgoingStatus)> {
    let outgoing = running.state().composer().outgoing.iter();
    outgoing.map(|sent| (&*sent.text, sent.status)).collect()
}

pub fn id(running: &Running, text: &str) -> OutgoingId {
    let mut outgoing = running.state().composer().outgoing.iter();
    outgoing.find(|sent| *sent.text == *text).expect("訊息").id
}

pub fn send_again(running: &mut Running, text: &str) {
    let again = Action::SendAgain(opened(running), id(running, text));
    running.apply(again);
}

pub fn talks_in(running: &mut Running, agent: &str, conversation: &str) {
    let [mut refunds, notes] = two_chats();
    refunds.agent = agent.into();
    refunds.conversation = conversation.into();
    running.computer.host.shows([refunds, notes]);
    running.settle();
}
