use std::ops::RangeInclusive;

pub const PANEL_WIDTHS: RangeInclusive<f32> = 260. ..=440.;
pub const PANEL_WIDTH_STEP: f32 = 10.;
pub(crate) const DEFAULT_PANEL_WIDTH: f32 = 300.;
const LEAST_CONVERSATION_WIDTH: f32 = 420.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelPlace {
    Beside,
    Over,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelSection {
    Usage,
    Todos,
    Agents,
    Changes,
}

impl PanelPlace {
    pub(crate) fn of(window: f32, sidebar: Option<f32>, panel: f32) -> Self {
        if window - sidebar.unwrap_or_default() - panel < LEAST_CONVERSATION_WIDTH {
            Self::Over
        } else {
            Self::Beside
        }
    }
}

impl PanelSection {
    pub(crate) const OF_A_CHAT: &[Self] = &[Self::Usage, Self::Todos, Self::Agents, Self::Changes];
    pub(crate) const ELSEWHERE: &[Self] = &[Self::Usage, Self::Todos];
    pub(crate) const ONLY_TODOS: &[Self] = &[Self::Todos];
    pub(crate) const BESIDE_A_DIFF: &[Self] = &[Self::Changes];
    pub(crate) const BESIDE_A_TERMINAL: &[Self] = &[Self::Changes];
}

pub(crate) fn panel_width(width: f32) -> f32 {
    width.clamp(*PANEL_WIDTHS.start(), *PANEL_WIDTHS.end())
}
