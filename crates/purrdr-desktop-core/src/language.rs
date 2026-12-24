use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

const SYSTEM: &str = "system";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    English,
    TraditionalChinese,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::English, Self::TraditionalChinese];

    pub fn name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::TraditionalChinese => "繁體中文",
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::TraditionalChinese => "zh-Hant",
        }
    }

    fn from_system_tag(tag: &str) -> Option<Self> {
        let locale = tag.split(['.', '@']).next()?.to_ascii_lowercase();
        let mut parts = locale.split(['-', '_']);
        let language = parts.next()?;
        let details: Vec<_> = parts.collect();
        let has = |part| details.contains(&part);
        match language {
            "en" => Some(Self::English),
            "zh" if has("hant") => Some(Self::TraditionalChinese),
            "zh" if has("hans") => None,
            "zh" if has("tw") || has("hk") || has("mo") => Some(Self::TraditionalChinese),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LanguageChoice {
    #[default]
    System,
    Fixed(Language),
}

impl LanguageChoice {
    pub fn language(self, system_languages: &[String]) -> Language {
        match self {
            Self::Fixed(language) => language,
            Self::System => system_languages
                .iter()
                .find_map(|tag| Language::from_system_tag(tag))
                .unwrap_or(Language::English),
        }
    }
}

impl Serialize for LanguageChoice {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Self::System => SYSTEM,
            Self::Fixed(language) => language.tag(),
        })
    }
}

impl<'de> Deserialize<'de> for LanguageChoice {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        if name == SYSTEM {
            return Ok(Self::System);
        }
        Language::ALL
            .into_iter()
            .find(|language| language.tag() == name)
            .map(Self::Fixed)
            .ok_or_else(|| de::Error::custom("unknown language"))
    }
}
