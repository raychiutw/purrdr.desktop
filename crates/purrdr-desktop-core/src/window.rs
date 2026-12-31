use serde::{Deserialize, Serialize};

const TWO_COLUMNS_WIDTH: f32 = 720.;
const DEFAULT_SIZE: (f32, f32) = (1080., 720.);
const CHAT_SIZE: (f32, f32) = (560., 640.);
const BESIDE: f32 = 28.;
const REACHABLE_WIDTH: f32 = 100.;
const REACHABLE_HEIGHT: f32 = 40.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Columns {
    One,
    Two,
}

impl Columns {
    pub fn for_width(width: f32) -> Self {
        if width < TWO_COLUMNS_WIDTH {
            Self::One
        } else {
            Self::Two
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Panes {
    pub sidebar: bool,
    pub content: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Area {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    pub id: Option<String>,
    pub usable: Area,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowPlacement {
    pub display: Option<String>,
    pub area: Area,
    pub maximized: bool,
}

impl WindowPlacement {
    pub const MINIMUM_SIZE: (f32, f32) = (480., 420.);

    pub fn opening_chat(saved: Option<&Self>, others: u8, displays: &[Display]) -> Self {
        Self::opening_beside(saved, CHAT_SIZE, others, displays)
    }

    pub fn opening_beside(
        saved: Option<&Self>,
        size: (f32, f32),
        others: u8,
        displays: &[Display],
    ) -> Self {
        let beside = displays.first().map(|display| {
            let (usable, moved) = (display.usable, BESIDE * f32::from(others));
            Self {
                display: display.id.clone(),
                area: Area::new(
                    usable.x + (usable.width - size.0) / 2. + moved,
                    usable.y + (usable.height - size.1).max(0.) / 2. + moved,
                    size.0,
                    size.1,
                ),
                maximized: false,
            }
        });
        Self::opening(saved.or(beside.as_ref()), displays)
    }

    pub fn opening(saved: Option<&Self>, displays: &[Display]) -> Self {
        let same_display =
            saved.and_then(|saved| displays.iter().find(|display| display.id == saved.display));
        let Some(display) = same_display.or(displays.first()) else {
            return Self {
                display: None,
                area: Area::new(0., 0., DEFAULT_SIZE.0, DEFAULT_SIZE.1),
                maximized: false,
            };
        };
        let usable = display.usable;
        let (width, height) =
            saved.map_or(DEFAULT_SIZE, |saved| (saved.area.width, saved.area.height));
        let width = width.min(usable.width).max(Self::MINIMUM_SIZE.0);
        let height = height.min(usable.height).max(Self::MINIMUM_SIZE.1);
        let position = saved
            .filter(|_| same_display.is_some())
            .map(|saved| (saved.area.x, saved.area.y))
            .filter(|(x, y)| {
                x + width >= usable.x + REACHABLE_WIDTH
                    && *x <= usable.x + usable.width - REACHABLE_WIDTH
                    && *y >= usable.y
                    && *y <= usable.y + usable.height - REACHABLE_HEIGHT
            })
            .unwrap_or((
                usable.x + (usable.width - width) / 2.,
                usable.y + (usable.height - height) / 2.,
            ));
        Self {
            display: display.id.clone(),
            area: Area::new(position.0, position.1, width, height),
            maximized: saved.is_some_and(|saved| saved.maximized),
        }
    }
}
