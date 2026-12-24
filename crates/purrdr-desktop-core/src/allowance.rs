use purrdr_relay_client as relay;
use relay::{Grant, Lasts};

use crate::clean::{clean, hides_letters};
use crate::{Language, Text};

const EDITS_FILES: &str = "acceptEdits";
const NEVER_ASKS: &str = "bypassPermissions";

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Allowance {
    lasts: Lasts,
    what: Vec<Allowed>,
}

#[derive(Clone, PartialEq, Eq)]
enum Allowed {
    Doing { tool: String, what: String },
    Tool(String),
    EditingFiles,
    Anything,
    Folder(String),
}

impl Allowance {
    pub fn read(grants: &relay::Grants) -> Option<Self> {
        let what: Option<Vec<_>> = grants.what.iter().map(Allowed::read).collect();
        Some(Self {
            lasts: grants.lasts,
            what: what.filter(|what| !what.is_empty())?,
        })
    }

    pub fn label(&self, language: Language) -> &'static str {
        let text = match (self.lasts, self.is_anything()) {
            (Lasts::Chat, false) => Text::AllowInChat,
            (Lasts::Project, false) => Text::AllowInProject,
            (Lasts::Everywhere, false) => Text::AllowEverywhere,
            (Lasts::Chat, true) => Text::AllowAnythingInChat,
            (Lasts::Project, true) => Text::AllowAnythingInProject,
            (Lasts::Everywhere, true) => Text::AllowAnythingEverywhere,
        };
        text.in_language(language)
    }

    pub fn told(&self, language: Language) -> Vec<String> {
        let place = match self.lasts {
            Lasts::Chat => Text::InThisChat,
            Lasts::Project => Text::InThisProject,
            Lasts::Everywhere => Text::InEveryProject,
        };
        let place = place.in_language(language);
        let told = self.what.iter().map(|allowed| allowed.told(language));
        told.map(|told| format!("{place}{told}")).collect()
    }

    pub fn is_anything(&self) -> bool {
        self.what.contains(&Allowed::Anything)
    }
}

impl Allowed {
    fn read(grant: &Grant) -> Option<Self> {
        Some(match grant {
            Grant::Rule { tool, content } => {
                let tool = in_full(tool)?;
                match content {
                    Some(what) => Self::Doing {
                        tool,
                        what: in_full(what)?,
                    },
                    None => Self::Tool(tool),
                }
            }
            Grant::Mode(mode) if mode == EDITS_FILES => Self::EditingFiles,
            Grant::Mode(mode) if mode == NEVER_ASKS => Self::Anything,
            Grant::Directory(folder) => Self::Folder(in_full(folder)?),
            _ => return None,
        })
    }

    fn told(&self, language: Language) -> String {
        let about = |text: Text, name: &str| text.in_language(language).replace("{name}", name);
        match self {
            Self::Doing { tool, what } => about(Text::ToolMayDo, tool) + what,
            Self::Tool(tool) => about(Text::ToolMayDoAnything, tool),
            Self::EditingFiles => Text::MayEditFiles.in_language(language).to_owned(),
            Self::Anything => Text::MayDoAnything.in_language(language).to_owned(),
            Self::Folder(folder) => about(Text::MayUseFolder, folder),
        }
    }
}

fn in_full(text: &str) -> Option<String> {
    let shown = clean(text);
    (shown == text && !shown.trim().is_empty() && !hides_letters(text)).then_some(shown)
}
