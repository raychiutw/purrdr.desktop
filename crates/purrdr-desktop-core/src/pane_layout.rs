use std::fmt;

use purrdr_relay_client::{self as relay, PaneId};

use crate::cause::Cause;
use crate::chats::{is_followed, shown_status};
use crate::host_book::Hosts;
use crate::requests::Requests;
use crate::{Chat, ChatKey, ChatStatus, Host, HostId, HostStatus};

const WHOLE: PaneShare = PaneShare {
    left: 0.,
    top: 0.,
    width: 1.,
    height: 1.,
};
const EDGE: f32 = 0.01;
const ROW_TO_COLUMN: f32 = 2.;
const USUAL_ASPECT: f32 = 1.65;
const NARROWEST: f32 = 0.5;
const WIDEST: f32 = 4.;

#[derive(Clone, PartialEq)]
pub struct TabLayout {
    pub tab: ChatKey,
    pub name: String,
    pub host: HostId,
    pub host_name: String,
    pub workspace: String,
    pub aspect: f32,
    pub stage: LayoutStage,
}

#[derive(Clone, PartialEq)]
pub enum LayoutStage {
    Loading,
    Shown(Vec<PaneCard>),
    Unreadable,
    HostTooOld,
}

#[derive(Clone, PartialEq)]
pub struct PaneCard {
    pub pane: PaneId,
    pub share: PaneShare,
    pub runs: PaneRuns,
    pub is_current: bool,
}

#[derive(Clone, PartialEq)]
pub enum PaneRuns {
    Agent {
        name: Option<String>,
        status: ChatStatus,
        last_message: Option<String>,
    },
    Terminal {
        title: Option<String>,
        folder: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneShare {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toward {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanePosition {
    Whole,
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Middle,
}

#[derive(Clone, PartialEq, Eq)]
pub struct TerminalTab {
    pub tab: ChatKey,
    pub name: String,
    pub workspace: String,
    pub host: String,
}

impl fmt::Debug for TabLayout {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let panes = match &self.stage {
            LayoutStage::Shown(panes) => Some(panes.len()),
            _ => None,
        };
        formatter
            .debug_struct("TabLayout")
            .field("panes", &panes)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for TerminalTab {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TerminalTab")
            .field("tab", &self.tab)
            .finish_non_exhaustive()
    }
}

impl PaneShare {
    fn of(area: relay::PaneArea, whole: &relay::TabLayout) -> Option<Self> {
        let share = |part: u32, of: u32| (of > 0).then_some(part as f32 / of as f32);
        Some(Self {
            left: share(area.left, whole.columns)?,
            top: share(area.top, whole.rows)?,
            width: share(area.columns, whole.columns)?,
            height: share(area.rows, whole.rows)?,
        })
    }

    fn right(self) -> f32 {
        self.left + self.width
    }

    fn bottom(self) -> f32 {
        self.top + self.height
    }

    fn turned(self) -> Self {
        Self {
            left: self.top,
            top: self.left,
            width: self.height,
            height: self.width,
        }
    }

    fn overlap_down(self, other: Self) -> f32 {
        self.bottom().min(other.bottom()) - self.top.max(other.top)
    }

    pub fn position(self) -> PanePosition {
        let at = |start: f32, end: f32| (start > EDGE, end < 1. - EDGE);
        let across = at(self.left, self.right());
        let down = at(self.top, self.bottom());
        match (across, down) {
            ((false, false), (false, false)) => PanePosition::Whole,
            ((false, true), (false, true)) => PanePosition::TopLeft,
            ((true, false), (false, true)) => PanePosition::TopRight,
            ((false, true), (true, false)) => PanePosition::BottomLeft,
            ((true, false), (true, false)) => PanePosition::BottomRight,
            ((false, true), _) => PanePosition::Left,
            ((true, false), _) => PanePosition::Right,
            (_, (false, true)) => PanePosition::Top,
            (_, (true, false)) => PanePosition::Bottom,
            _ => PanePosition::Middle,
        }
    }
}

impl TabLayout {
    pub fn panes(&self) -> &[PaneCard] {
        match &self.stage {
            LayoutStage::Shown(panes) => panes,
            _ => &[],
        }
    }

    pub fn next(&self, from: &PaneId, toward: Toward) -> Option<&PaneId> {
        let from = self.panes().iter().find(|card| card.pane == *from)?;
        let seen = |share: PaneShare| match toward {
            Toward::Left | Toward::Right => share,
            Toward::Up | Toward::Down => share.turned(),
        };
        let here = seen(from.share);
        let ahead = self.panes().iter().filter_map(|card| {
            let there = seen(card.share);
            let distance = match toward {
                Toward::Left | Toward::Up => here.left - there.right(),
                Toward::Right | Toward::Down => there.left - here.right(),
            };
            let overlap = here.overlap_down(there);
            (distance > -EDGE && overlap > 0.).then_some((card, distance, overlap))
        });
        let nearest = ahead.min_by(|(_, near, wide), (_, far, narrow)| {
            let is_as_far = (near - far).abs() < EDGE;
            if is_as_far {
                narrow.total_cmp(wide)
            } else {
                near.total_cmp(far)
            }
        });
        nearest.map(|(card, ..)| &card.pane)
    }

    pub(crate) fn of(
        key: &ChatKey,
        selected: Option<&ChatKey>,
        chats: &[Chat],
        hosts: &Hosts,
        requests: &Requests,
    ) -> Option<Self> {
        let host = hosts.shown_as(key.host())?;
        let tab = hosts.tab(key);
        let known = hosts.chat(key);
        if tab.is_none() && known.is_none() && hosts.workspaces(key.host()).is_some() {
            return None;
        }
        let current = selected
            .and_then(|chat| hosts.chat(chat))
            .map(|chat| chat.id.pane());
        let workspace = tab.map(|(workspace, _)| workspace.name.clone());
        let workspace = workspace.or(known.map(|chat| chat.workspace.clone()));
        let name = tab.map(|(_, tab)| tab.name.clone());
        let name = name.filter(|name| !name.is_empty()).or(workspace.clone());
        let stage = stage(&host, tab, hosts, |workspace, pane, share| {
            let runs = match &pane.agent {
                Some(agent) => {
                    let listed = chats.iter().find(|chat| {
                        let listed = hosts.chat(&chat.key);
                        listed.is_some_and(|listed| listed.id.pane() == pane.id)
                    });
                    let chat = workspace.chat(&pane.id);
                    let said = agent.last_message.as_ref().map(|last| last.text.clone());
                    let status = chat.map_or(agent.status, |chat| requests.status(&host.id, &chat));
                    PaneRuns::Agent {
                        name: agent.name.clone(),
                        status: listed.map_or_else(
                            || shown_status(host.herdr_status(), status),
                            |chat| chat.status,
                        ),
                        last_message: listed
                            .and_then(Chat::last_message)
                            .map(str::to_owned)
                            .or(said),
                    }
                }
                None => PaneRuns::Terminal {
                    title: pane.title.clone(),
                    folder: pane.folder.clone(),
                },
            };
            PaneCard {
                pane: pane.id.clone(),
                share,
                runs,
                is_current: current.as_ref() == Some(&pane.id),
            }
        });
        Some(Self {
            tab: key.clone(),
            name: name.unwrap_or_default(),
            host: host.id.clone(),
            host_name: host.name.clone(),
            workspace: workspace.unwrap_or_default(),
            aspect: tab
                .and_then(|(_, tab)| tab.layout.as_ref())
                .map_or(USUAL_ASPECT, aspect),
            stage,
        })
    }
}

fn stage(
    host: &Host,
    tab: Option<(&relay::Workspace, &relay::Tab)>,
    hosts: &Hosts,
    card: impl Fn(&relay::Workspace, &relay::Pane, PaneShare) -> PaneCard,
) -> LayoutStage {
    let trouble = hosts.workspaces_trouble(&host.id);
    if trouble == Some(Cause::HostTooOld) {
        return LayoutStage::HostTooOld;
    }
    if !is_followed(host.herdr_status())
        || trouble.is_some_and(|cause| !matches!(cause, Cause::Line(_)))
    {
        return LayoutStage::Unreadable;
    }
    match tab {
        Some((workspace, tab)) => {
            let Some(shares) = shares(tab) else {
                return LayoutStage::HostTooOld;
            };
            let panes = tab.panes.iter().zip(shares);
            let cards = panes.map(|(pane, share)| card(workspace, pane, share));
            let mut cards: Vec<_> = cards.collect();
            cards.sort_by(|one, other| {
                let (one, other) = (one.share, other.share);
                let across = one.left.total_cmp(&other.left);
                across.then(one.top.total_cmp(&other.top))
            });
            LayoutStage::Shown(cards)
        }
        None if trouble.is_some() && host.herdr_status() == HostStatus::Connected => {
            LayoutStage::Unreadable
        }
        None => LayoutStage::Loading,
    }
}

fn aspect(layout: &relay::TabLayout) -> f32 {
    if layout.columns == 0 || layout.rows == 0 {
        return USUAL_ASPECT;
    }
    let aspect = layout.columns as f32 / (layout.rows as f32 * ROW_TO_COLUMN);
    aspect.clamp(NARROWEST, WIDEST)
}

fn shares(tab: &relay::Tab) -> Option<Vec<PaneShare>> {
    if tab.panes.len() == 1 {
        return Some(vec![WHOLE]);
    }
    let layout = tab.layout.as_ref()?;
    let placed = tab.panes.iter().map(|pane| {
        let mut places = layout.panes.iter();
        let place = places.find(|place| place.pane == pane.id)?;
        PaneShare::of(place.area, layout)
    });
    placed.collect::<Option<_>>().or_else(|| {
        let width = 1. / tab.panes.len() as f32;
        let columns = (0..tab.panes.len()).map(|place| PaneShare {
            left: place as f32 * width,
            width,
            ..WHOLE
        });
        Some(columns.collect())
    })
}

pub(crate) fn terminal_tabs(hosts: &Hosts) -> Vec<TerminalTab> {
    let shown = hosts.shown().into_iter();
    let shown = shown.filter(|host| host.herdr_status() == HostStatus::Connected);
    let tabs = shown.flat_map(|host| {
        let workspaces = hosts.workspaces(&host.id).unwrap_or_default().iter();
        let tabs = workspaces.flat_map(|workspace| {
            let tabs = workspace.tabs.iter().filter(|tab| {
                !tab.panes.is_empty() && tab.panes.iter().all(|pane| pane.agent.is_none())
            });
            tabs.map(|tab| TerminalTab {
                tab: ChatKey::of_tab(&host.id, &tab.id),
                name: tab.name.clone(),
                workspace: workspace.name.clone(),
                host: host.name.clone(),
            })
        });
        tabs.collect::<Vec<_>>()
    });
    tabs.collect()
}
