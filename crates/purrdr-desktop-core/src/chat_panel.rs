use std::ops::RangeInclusive;

pub const PANEL_WIDTHS: RangeInclusive<f32> = 260. ..=440.;
pub(crate) const DEFAULT_PANEL_WIDTH: f32 = 300.;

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
    pub(crate) fn of(_window: f32, _sidebar: Option<f32>, _panel: f32) -> Self {
        Self::Beside
    }
}

pub(crate) fn panel_width(width: f32) -> f32 {
    width
}
