use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;

static TABLE: LazyLock<HashMap<String, Entry>> = LazyLock::new(|| {
    let file: File =
        serde_json::from_str(include_str!("../design/tokens.json")).expect("色票檔讀得懂");
    file.color
        .tokens
        .into_iter()
        .map(|entry| (entry.name.clone(), entry))
        .collect()
});

macro_rules! tokens {
    ($($name:ident = $key:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Token {
            $($name,)*
        }

        impl Token {
            pub const ALL: &[Self] = &[$(Self::$name,)*];

            fn key(self) -> &'static str {
                match self {
                    $(Self::$name => $key,)*
                }
            }
        }
    };
}

tokens! {
    Page = "page",
    SurfaceChat = "surface-chat",
    SurfaceCard = "surface-card",
    SurfaceField = "surface-field",
    SurfaceList = "surface-list",
    SurfaceSelected = "surface-selected",
    SurfaceRaised = "surface-raised",
    DisabledFill = "disabled-fill",
    PressedWash = "pressed-wash",
    Separator = "separator",
    Ink = "ink",
    InkSecondary = "ink-secondary",
    InkPlaceholder = "ink-placeholder",
    Accent = "accent",
    OnAccent = "on-accent",
    AccentText = "accent-text",
    AccentWash = "accent-wash",
    IconWash = "accent-wash-strong",
    SelectedFill = "avatar-3",
    Avatar1 = "avatar-1",
    Avatar2 = "avatar-2",
    Avatar4 = "avatar-4",
    Avatar5 = "avatar-5",
    Avatar6 = "avatar-6",
    SearchHighlight = "search-highlight",
    OnFill = "on-fill",
    StatusNeedsYou = "status-needs-you",
    StatusWorking = "status-working",
    StatusIdle = "status-idle",
    Destructive = "destructive",
    BubbleUser = "bubble-user",
    OnBubbleUser = "on-bubble-user",
    BubbleAgent = "bubble-agent",
    OnBubbleAgent = "on-bubble-agent",
    SurfaceInset = "surface-inset",
    CapsuleWash = "capsule-wash",
    QuoteBar = "quote-bar",
    NeedsYouWash = "needs-you-wash",
    DiffAddedWash = "diff-added-wash",
    DiffRemovedWash = "diff-removed-wash",
    SyntaxKeyword = "syntax-keyword",
    SyntaxString = "syntax-string",
    SyntaxComment = "syntax-comment",
    SyntaxNumber = "syntax-number",
    SyntaxType = "syntax-type",
    SyntaxFunction = "syntax-function",
    SyntaxAttribute = "syntax-attribute",
    SyntaxMeta = "syntax-meta",
    SyntaxLiteral = "syntax-literal",
    SyntaxVariable = "syntax-variable",
    SyntaxBuiltIn = "syntax-built-in",
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PaletteMode {
    Light,
    Dark,
    LightHighContrast,
    DarkHighContrast,
}

impl PaletteMode {
    pub const ALL: [Self; 4] = [
        Self::Light,
        Self::Dark,
        Self::LightHighContrast,
        Self::DarkHighContrast,
    ];

    pub fn new(dark: bool, high_contrast: bool) -> Self {
        match (dark, high_contrast) {
            (false, false) => Self::Light,
            (true, false) => Self::Dark,
            (false, true) => Self::LightHighContrast,
            (true, true) => Self::DarkHighContrast,
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark | Self::DarkHighContrast)
    }

    fn key(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::LightHighContrast => "light-high-contrast",
            Self::DarkHighContrast => "dark-high-contrast",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub opacity: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Palette {
    mode: PaletteMode,
}

impl Palette {
    pub fn new(mode: PaletteMode) -> Self {
        Self { mode }
    }

    pub fn color(self, token: Token) -> Color {
        let entry = &TABLE[token.key()];
        let mode = self.mode.key();
        let mut value = &entry.value[mode];
        while let Some(name) = value.strip_prefix('{').and_then(|v| v.strip_suffix('}')) {
            value = &TABLE[name].value[mode];
        }
        let digits = value.strip_prefix('#').expect("色碼以 # 開頭");
        let [_, red, green, blue] = u32::from_str_radix(digits, 16)
            .expect("色碼是十六進位")
            .to_be_bytes();
        Color {
            red,
            green,
            blue,
            opacity: entry.opacity.get(mode).copied().unwrap_or(1.),
        }
    }

    pub fn shade(self) -> Token {
        if self.mode.is_dark() {
            Token::Page
        } else {
            Token::Ink
        }
    }

    pub fn plain_button(self) -> Token {
        if self.mode.is_dark() {
            Token::BubbleAgent
        } else {
            Token::SurfaceField
        }
    }
}

#[derive(Deserialize)]
struct File {
    color: Colors,
}

#[derive(Deserialize)]
struct Colors {
    tokens: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    name: String,
    value: HashMap<String, String>,
    #[serde(default)]
    opacity: HashMap<String, f32>,
}
