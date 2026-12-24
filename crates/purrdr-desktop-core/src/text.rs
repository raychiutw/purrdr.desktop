use crate::Language;

macro_rules! texts {
    ($($name:ident { en: $english:literal, zh_hant: $chinese:literal $(,)? })*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Text {
            $($name,)*
        }

        impl Text {
            pub const ALL: &[Self] = &[$(Self::$name,)*];

            pub fn in_language(self, language: Language) -> &'static str {
                match (self, language) {
                    $(
                        (Self::$name, Language::English) => $english,
                        (Self::$name, Language::TraditionalChinese) => $chinese,
                    )*
                }
            }
        }
    };
}

texts! {
    NoChats {
        en: "Your chats will appear here after you add a host",
        zh_hant: "加入主機後，聊天會出現在這裡",
    }
    NoHosts {
        en: "Watch Your Agents Work from Your Computer",
        zh_hant: "從電腦看著 Agent 工作",
    }
    WhyAddAHost {
        en: "Add a host to read chats, reply, and approve what your agents want to do.",
        zh_hant: "加入一台主機，就能看聊天、回覆，並核准 Agent 要做的事。",
    }
    AddHost {
        en: "Add Host",
        zh_hant: "新增主機",
    }
    AddHostUnavailable {
        en: "You can't add a host in this version yet. This will come in a later version.",
        zh_hant: "這個版本還不能新增主機，之後的版本才會加入。",
    }
    ToggleSidebar {
        en: "Show or Hide Sidebar",
        zh_hant: "顯示或隱藏側邊欄",
    }
    Back {
        en: "Back",
        zh_hant: "返回",
    }
    Settings {
        en: "Settings",
        zh_hant: "設定",
    }
    General {
        en: "General",
        zh_hant: "一般",
    }
    Appearance {
        en: "Appearance",
        zh_hant: "外觀",
    }
    About {
        en: "About",
        zh_hant: "關於",
    }
    Language {
        en: "Language",
        zh_hant: "語言",
    }
    FollowSystem {
        en: "Same as System",
        zh_hant: "跟隨系統",
    }
    Light {
        en: "Light",
        zh_hant: "淺色",
    }
    Dark {
        en: "Dark",
        zh_hant: "深色",
    }
    Version {
        en: "Version",
        zh_hant: "版本",
    }
    ThirdPartyLicenses {
        en: "Third-Party Licenses",
        zh_hant: "第三方授權",
    }
    SettingsNotSaved {
        en: "Your changes work for now, but couldn't be saved. They will be gone the next time you open Purrdr.",
        zh_hant: "更改已經生效，但沒有存起來。下次開啟 Purrdr 時會恢復原本的設定。",
    }
    Menu {
        en: "Menu",
        zh_hant: "選單",
    }
    AboutPurrdr {
        en: "About Purrdr",
        zh_hant: "關於 Purrdr",
    }
    OpenSettings {
        en: "Settings…",
        zh_hant: "設定…",
    }
    Services {
        en: "Services",
        zh_hant: "服務",
    }
    HidePurrdr {
        en: "Hide Purrdr",
        zh_hant: "隱藏 Purrdr",
    }
    HideOthers {
        en: "Hide Others",
        zh_hant: "隱藏其他",
    }
    ShowAll {
        en: "Show All",
        zh_hant: "顯示全部",
    }
    Quit {
        en: "Quit Purrdr",
        zh_hant: "結束 Purrdr",
    }
    FileMenu {
        en: "File",
        zh_hant: "檔案",
    }
    CloseWindow {
        en: "Close Window",
        zh_hant: "關閉視窗",
    }
    ViewMenu {
        en: "View",
        zh_hant: "顯示方式",
    }
    FullScreen {
        en: "Enter or Exit Full Screen",
        zh_hant: "進入或離開全螢幕",
    }
    WindowMenu {
        en: "Window",
        zh_hant: "視窗",
    }
    Minimize {
        en: "Minimize",
        zh_hant: "縮到最小",
    }
    Zoom {
        en: "Zoom",
        zh_hant: "縮放",
    }
}
