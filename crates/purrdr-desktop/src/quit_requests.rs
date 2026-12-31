use gpui_kit::App;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuitAskedBy {
    Person,
    System,
}

#[derive(Clone)]
pub struct QuitRequests;

impl QuitRequests {
    pub fn new(_: &mut App) -> Self {
        Self
    }

    pub fn may_quit(&self, _: QuitAskedBy) -> bool {
        true
    }
}
