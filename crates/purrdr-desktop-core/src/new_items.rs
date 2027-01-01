use purrdr_relay_client::{CannotCreateReason, CreatableKind, SourceId};

use crate::tools_here::{FirstStep, ToolsHere};
use crate::{Host, HostId, HostStatus, ToolHere};

const OFFERED_ELSEWHERE: [fn(SourceId) -> NewItem; 3] =
    [NewItem::InProject, NewItem::Bot, NewItem::BotGroup];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NewItem {
    Chat,
    PlainChat(SourceId),
    InProject(SourceId),
    Bot(SourceId),
    BotGroup(SourceId),
}

impl NewItem {
    fn of(known: &ToolHere, kind: CreatableKind) -> Option<Self> {
        let id = &known.tool.id;
        match kind {
            CreatableKind::Chat if known.tool.is_herdr() => Some(Self::Chat),
            CreatableKind::Chat => Some(Self::PlainChat(id.clone())),
            CreatableKind::Project => Some(Self::InProject(id.clone())),
            CreatableKind::Bot => Some(Self::Bot(id.clone())),
            CreatableKind::BotGroup => Some(Self::BotGroup(id.clone())),
            _ => None,
        }
    }

    pub fn tool(&self) -> Option<&SourceId> {
        match self {
            Self::Chat => None,
            Self::PlainChat(tool)
            | Self::InProject(tool)
            | Self::Bot(tool)
            | Self::BotGroup(tool) => Some(tool),
        }
    }

    pub(crate) fn kind(&self) -> CreatableKind {
        match self {
            Self::Chat | Self::PlainChat(_) => CreatableKind::Chat,
            Self::InProject(_) => CreatableKind::Project,
            Self::Bot(_) => CreatableKind::Bot,
            Self::BotGroup(_) => CreatableKind::BotGroup,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewItemGroup {
    pub tool: String,
    pub items: Vec<NewItem>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NothingNew {
    ReadOnly { host: String },
    UpdateHost { host: HostId, tool: String },
    NoTool { host: HostId, name: String },
    TurnedOff { tool: String },
    NotOffered { host: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewItems {
    pub groups: Vec<NewItemGroup>,
    pub instead: Option<NothingNew>,
    pub first: NewItem,
}

impl Default for NewItems {
    fn default() -> Self {
        Self::of(vec![NewItemGroup {
            tool: crate::elsewhere::HERDR_NAME.into(),
            items: vec![NewItem::Chat],
        }])
    }
}

impl NewItems {
    fn of(groups: Vec<NewItemGroup>) -> Self {
        let mut items = groups.iter().flat_map(|group| &group.items);
        Self {
            first: items.next().cloned().unwrap_or(NewItem::Chat),
            groups,
            instead: None,
        }
    }

    pub fn opens_at_once(&self) -> bool {
        self.instead.is_none() && self.rest().next().is_none()
    }

    pub(crate) fn has_no_tool(&self) -> bool {
        matches!(self.instead, Some(NothingNew::NoTool { .. }))
    }

    pub fn rest(&self) -> impl Iterator<Item = &NewItem> {
        let items = self.groups.iter().flat_map(|group| &group.items);
        items.filter(|item| **item != self.first)
    }

    pub(crate) fn on(
        host: &Host,
        tools: Option<&ToolsHere>,
        cannot_tell: bool,
        others: &[(SourceId, String)],
    ) -> Self {
        let known = others.first().cloned();
        let known = known.or_else(|| tools?.other_to_offer());
        let Some((other, name)) = &known else {
            return Self::default();
        };
        let instead = |groups, why, first| Self {
            groups,
            instead: Some(why),
            first,
        };
        let in_project = NewItem::InProject(other.clone());
        if host.read_only {
            let why = NothingNew::ReadOnly {
                host: host.name.clone(),
            };
            return instead(Vec::new(), why, in_project);
        }
        let Some(tools) = tools else {
            if host.herdr_status() == HostStatus::Connected {
                return Self::default();
            }
            if !cannot_tell {
                return Self {
                    first: in_project,
                    ..Self::of(Vec::new())
                };
            }
            let groups = others.iter().map(|(tool, name)| NewItemGroup {
                tool: name.clone(),
                items: OFFERED_ELSEWHERE.map(|item| item(tool.clone())).into(),
            });
            let why = NothingNew::UpdateHost {
                host: host.id.clone(),
                tool: name.clone(),
            };
            return instead(groups.collect(), why, in_project);
        };
        let groups = tools.all().iter().filter_map(|known| {
            let kinds = known.creates.iter();
            let items: Vec<_> = kinds.filter_map(|kind| NewItem::of(known, *kind)).collect();
            (!items.is_empty()).then(|| NewItemGroup {
                tool: known.tool.name.clone(),
                items,
            })
        });
        let groups: Vec<_> = groups.collect();
        if !groups.is_empty() {
            return Self::of(groups);
        }
        let to_set_up = match tools.first_step() {
            FirstStep::Start => None,
            FirstStep::SetUp(tools) | FirstStep::Choose(tools) => tools.first().copied(),
        };
        if let Some(known) = to_set_up {
            let why = NothingNew::NoTool {
                host: host.id.clone(),
                name: host.name.clone(),
            };
            let first = match known.tool.is_herdr() {
                true => NewItem::Chat,
                false => NewItem::InProject(known.tool.id.clone()),
            };
            return instead(Vec::new(), why, first);
        }
        let mut all = tools.all().iter();
        let turned_off = all.find(|known| {
            let mut refused = known.cannot_create.iter();
            refused.any(|(_, why)| *why == CannotCreateReason::TurnedOff)
        });
        let why = match turned_off {
            Some(known) => NothingNew::TurnedOff {
                tool: known.tool.name.clone(),
            },
            None => NothingNew::NotOffered {
                host: host.name.clone(),
            },
        };
        instead(Vec::new(), why, in_project)
    }
}
