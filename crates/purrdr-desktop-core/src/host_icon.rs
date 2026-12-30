use serde::{Deserialize, Deserializer, Serialize, Serializer};

macro_rules! icons {
    ($($(#[$default:ident])? $icon:ident = $saved_as:literal,)*) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub enum HostIcon {
            $($(#[$default])? $icon,)*
        }

        impl HostIcon {
            pub const ALL: [Self; [$($saved_as),*].len()] = [$(Self::$icon),*];

            pub fn saved_as(self) -> &'static str {
                match self {
                    $(Self::$icon => $saved_as,)*
                }
            }
        }
    };
}

icons! {
    #[default]
    Desktop = "desktop",
    Laptop = "laptop",
    MacMini = "macMini",
    Rack = "rack",
    Pc = "pc",
    Display = "display",
    Board = "board",
    Console = "console",
    Home = "home",
    Cloud = "cloud",
    Terminal = "terminal",
    None = "none",
}

const OLD_RACK: &str = "server";

impl HostIcon {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

impl Serialize for HostIcon {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.saved_as())
    }
}

impl<'de> Deserialize<'de> for HostIcon {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let saved = String::deserialize(deserializer)?;
        if saved == OLD_RACK {
            return Ok(Self::Rack);
        }
        let known = Self::ALL.into_iter().find(|icon| icon.saved_as() == saved);
        Ok(known.unwrap_or_default())
    }
}
