use purrdr_desktop_core::{
    Action, Content, NewInSource, NewItem, NewItemAct, NewItemStage, SourceId, Typed,
};
use purrdr_desktop_testing::{Computer, FakeProject, FakeSource, FakeTool, Herdr};
use serde_json::Value;

use super::Running;

pub type Source = (&'static str, &'static str);

pub const SOURCES: [Source; 2] = [("nestor", "Nestor"), ("quill", "Quill")];
pub const CREATE: &str = "agent_source.create";

pub fn with(tools: impl IntoIterator<Item = FakeTool>, herdr: Herdr, source: Source) -> Running {
    let computer = Computer::new();
    let host = &computer.host;
    host.upkeep().tells_what_can_be_created();
    host.upkeep().has_tools(tools);
    host.herdr(herdr);
    host.has_sources([FakeSource::new(source.0, source.1)]);
    host.has_projects([
        FakeProject::new("p1", "payments", "/home/ada/payments").workspace("w1", "main"),
        FakeProject::new("p2", "catalog", "/home/ada/catalog"),
    ]);
    host.has_bots([("b1", "Reviewer"), ("b2", "Scribe")]);
    let mut running = Running::with_the_host_of(computer);
    running.finish_retries();
    running
}

pub fn beside_herdr(source: Source) -> Running {
    let tool = FakeTool::new(source.0, source.1);
    with([FakeTool::HERDR, tool], Herdr::Running, source)
}

pub fn id(source: Source) -> SourceId {
    SourceId::from(source.0.to_owned())
}

pub fn opening(source: Source, item: fn(SourceId) -> NewItem) -> Running {
    let mut running = beside_herdr(source);
    running.apply(Action::New(item(id(source))));
    running
}

pub fn act(running: &mut Running, act: NewItemAct) {
    running.apply(Action::OnNewItem(act));
}

pub fn form(running: &Running) -> &NewInSource {
    match running.state().content() {
        Content::NewInSource(new) => new,
        _ => panic!("應該正在新增"),
    }
}

pub fn is_filling(running: &Running) -> bool {
    matches!(running.state().content(), Content::NewInSource(_))
}

pub fn stage(running: &Running) -> &NewItemStage {
    &form(running).stage
}

pub fn name(running: &mut Running, name: &str) {
    act(running, NewItemAct::Name(Typed::new(name)));
}

pub fn write(running: &mut Running, message: &str) {
    act(running, NewItemAct::Write(Typed::new(message)));
}

pub fn start(running: &mut Running) {
    act(running, NewItemAct::Start);
    running.settle();
    running.settle();
}

pub fn asked(running: &Running) -> Vec<Value> {
    running.computer.host.asked_to(CREATE)
}
