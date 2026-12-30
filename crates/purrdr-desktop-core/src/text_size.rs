use serde::{Deserialize, Deserializer, Serialize};

const SIZES: [u16; 8] = [80, 90, 100, 110, 125, 150, 175, 200];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextChange {
    Larger,
    Smaller,
    Default,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct TextSize(u16);

impl Default for TextSize {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl TextSize {
    pub const DEFAULT: Self = Self(100);

    pub fn percent(self) -> u16 {
        self.0
    }

    pub fn is_default(&self) -> bool {
        *self == Self::DEFAULT
    }

    pub fn can(self, change: TextChange) -> bool {
        self.after(change) != self
    }

    pub(crate) fn change(&mut self, change: TextChange) {
        *self = self.after(change);
    }

    fn after(self, change: TextChange) -> Self {
        let mut sizes = SIZES.into_iter();
        let next = match change {
            TextChange::Larger => sizes.find(|size| *size > self.0),
            TextChange::Smaller => sizes.rfind(|size| *size < self.0),
            TextChange::Default => Some(Self::DEFAULT.0),
        };
        next.map_or(self, Self)
    }
}

impl<'de> Deserialize<'de> for TextSize {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let kept = f64::deserialize(deserializer)?;
        let distance = |size: &u16| (f64::from(*size) - kept).abs();
        let nearest = SIZES
            .into_iter()
            .min_by(|one, other| distance(one).total_cmp(&distance(other)));
        Ok(nearest.map_or_else(Self::default, Self))
    }
}
