use crate::Text;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoginItemStatus {
    #[default]
    Off,
    On,
    NeedsApproval,
    MustMove,
    NotAdded,
    NotRemoved,
}

impl LoginItemStatus {
    pub fn is_on(self) -> bool {
        matches!(self, Self::On | Self::NotRemoved)
    }

    pub fn trouble(self) -> Option<Text> {
        match self {
            Self::Off | Self::On => None,
            Self::NeedsApproval => Some(Text::AllowAtLogin),
            Self::MustMove => Some(Text::MoveToApplications),
            Self::NotAdded => Some(Text::NotOpeningAtLogin),
            Self::NotRemoved => Some(Text::StillOpeningAtLogin),
        }
    }

    pub(crate) fn learn(&mut self, learned: Self) {
        let still_failed = matches!(
            (*self, learned),
            (Self::NotAdded, Self::Off) | (Self::NotRemoved, Self::On)
        );
        if !still_failed {
            *self = learned;
        }
    }
}
