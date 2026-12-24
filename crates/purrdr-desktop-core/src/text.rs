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
    Host {
        en: "Host",
        zh_hant: "主機",
    }
    Hosts {
        en: "Hosts",
        zh_hant: "主機",
    }
    Copy {
        en: "Copy",
        zh_hant: "拷貝",
    }
    Copied {
        en: "Copied",
        zh_hant: "已拷貝",
    }
    Cancel {
        en: "Cancel",
        zh_hant: "取消",
    }
    Continue {
        en: "Continue",
        zh_hant: "繼續",
    }
    RunOnHost {
        en: "On the host, open a terminal and run:",
        zh_hant: "在主機打開終端機，執行：",
    }
    PasteTheLink {
        en: "Copy the link it shows and paste it here:",
        zh_hant: "拷貝它顯示的連結，貼在這裡：",
    }
    PasteLink {
        en: "Paste link",
        zh_hant: "貼上連結",
    }
    KeepHostScreenOpen {
        en: "Keep that screen open on the host.",
        zh_hant: "主機上的那個畫面先不要關。",
    }
    NotALink {
        en: "This isn't a complete pairing link. Copy the whole link on the host, then paste it again.",
        zh_hant: "這不是完整的配對連結。請在主機拷貝整個連結，再貼一次。",
    }
    ConnectingToHost {
        en: "Connecting to the Host…",
        zh_hant: "正在連上主機…",
    }
    EnterCodeOnHost {
        en: "Enter These 6 Digits on the Host",
        zh_hant: "在主機輸入這 6 位數",
    }
    VerificationCode {
        en: "Verification code",
        zh_hant: "驗證碼",
    }
    WhereToEnterCode {
        en: "Go back to the terminal on the host and enter the digits above. You can also approve this computer from a device that already uses this host.",
        zh_hant: "回到主機的終端機畫面，輸入上面的數字。也可以在已經加入這台主機的裝置上核准。",
    }
    SavingHost {
        en: "Saving the Host…",
        zh_hant: "正在儲存主機…",
    }
    HostAdded {
        en: "Host Added",
        zh_hant: "已加入主機",
    }
    HostName {
        en: "Host Name",
        zh_hant: "主機名稱",
    }
    ShowChats {
        en: "Show Chats",
        zh_hant: "看聊天",
    }
    PasteNewLink {
        en: "Paste a New Link",
        zh_hant: "貼上新的連結",
    }
    LinkNotAccepted {
        en: "This Link No Longer Works",
        zh_hant: "這個連結已經不能用了",
    }
    LinkNotAcceptedNext {
        en: "A link works only once and expires after a few minutes. Run this on the host again to get a new one.",
        zh_hant: "連結只能用一次，幾分鐘後就失效。請在主機再執行一次。",
    }
    PairingDenied {
        en: "The Host Said No",
        zh_hant: "主機沒有同意",
    }
    PairingDeniedNext {
        en: "Someone declined this computer on the host or another device. If that was a mistake, run this on the host again.",
        zh_hant: "有人在主機或另一台裝置上拒絕了這台電腦。如果是按錯了，請在主機再執行一次。",
    }
    NoApprover {
        en: "No One Can Approve This Computer",
        zh_hant: "現在沒有人能核准這台電腦",
    }
    NoApproverNext {
        en: "Run this on the host and keep that screen open. You will enter the 6 digits there.",
        zh_hant: "請在主機執行這個指令，而且不要關掉那個畫面。等一下要在那裡輸入 6 位數。",
    }
    DifferentHost {
        en: "This Is a Different Host",
        zh_hant: "連到的不是同一台主機",
    }
    DifferentHostNext {
        en: "Nothing was sent to it. Run this on the host you want to add, then use the new link.",
        zh_hant: "沒有送出任何資料。請在你要加入的主機執行，再用新的連結。",
    }
    HostTooOld {
        en: "Purrdr on the Host Needs an Update",
        zh_hant: "主機上的 Purrdr 需要更新",
    }
    HostTooOldNext {
        en: "Run this on the host. When it finishes, get a new link and try again.",
        zh_hant: "請在主機執行這個指令。更新完成後，取得新的連結再試一次。",
    }
    HostOffline {
        en: "The Host Is Offline",
        zh_hant: "主機離線",
    }
    HostOfflineNext {
        en: "Make sure the host is on, awake, and online. Then run this on the host again.",
        zh_hant: "請確認主機已開機、沒有睡眠，而且連得上網路，然後在主機再執行一次。",
    }
    RelayUnreachable {
        en: "Can't Reach the Relay Service",
        zh_hant: "連不上中繼服務",
    }
    RelayUnreachableNext {
        en: "This network may be blocking it. Try another network, such as your phone's hotspot. Then run this on the host again.",
        zh_hant: "可能是目前的網路擋住了。請換一個網路，例如手機的個人熱點，然後在主機再執行一次。",
    }
    RelayBusy {
        en: "The Relay Service Is Busy",
        zh_hant: "中繼服務忙碌中",
    }
    RelayBusyNext {
        en: "Wait a few minutes, then run this on the host again.",
        zh_hant: "請等幾分鐘，然後在主機再執行一次。",
    }
    TooManyDevices {
        en: "Too Many Devices Are Connected",
        zh_hant: "連著這台主機的裝置太多了",
    }
    TooManyDevicesNext {
        en: "Close Purrdr on another device and wait a moment. Then run this on the host again.",
        zh_hant: "請先在另一台裝置關掉 Purrdr，等一下，然後在主機再執行一次。",
    }
    HostBusy {
        en: "The Host Is Busy",
        zh_hant: "主機忙碌中",
    }
    HostBusyNext {
        en: "Wait a minute, then run this on the host again.",
        zh_hant: "請等一分鐘，然後在主機再執行一次。",
    }
    NoSecureStorage {
        en: "This Computer Can't Store the Sign-In Safely",
        zh_hant: "這台電腦沒辦法安全保存登入資料",
    }
    NoSecureStorageNext {
        en: "Purrdr keeps it only in your system's password storage, which isn't responding. Unlock or turn on that storage, then try again. The host was not contacted.",
        zh_hant: "Purrdr 只把登入資料放在系統的密碼儲存區，但它現在沒有回應。請先解鎖或開啟它，再試一次。還沒有聯絡主機。",
    }
    HostNotSaved {
        en: "The Host Couldn't Be Saved",
        zh_hant: "主機沒有存起來",
    }
    HostNotSavedNext {
        en: "Nothing was kept on this computer. Make sure your system's password storage is unlocked and the disk isn't full. Then run this on the host again.",
        zh_hant: "這台電腦沒有留下任何資料。請確認系統的密碼儲存區已解鎖、磁碟還有空間，然後在主機再執行一次。",
    }
    PairingFailed {
        en: "The Host Couldn't Be Added",
        zh_hant: "沒有加入主機",
    }
    PairingFailedNext {
        en: "The connection ended and the reason isn't known. Make sure the host is online, then run this on the host again.",
        zh_hant: "連線中斷了，原因不明。請確認主機連得上網路，然後在主機再執行一次。",
    }
    ThisComputerMayRemain {
        en: "The host may still list this computer.",
        zh_hant: "主機的裝置清單可能還留著這台電腦。",
    }
    HostMayRemember {
        en: "{name} may still list this computer. To check, run this on the host. If you see this computer, run purrdr revoke followed by its ID.",
        zh_hant: "{name} 的裝置清單可能還留著這台電腦。要確認的話，請在主機執行這個指令；看到這台電腦時，再執行 purrdr revoke 加上它的 ID。",
    }
    SomeHostMayRemember {
        en: "The host you stopped adding may still list this computer. To check, run this on the host. If you see this computer, run purrdr revoke followed by its ID.",
        zh_hant: "剛才取消加入的主機，裝置清單可能還留著這台電腦。要確認的話，請在主機執行這個指令；看到這台電腦時，再執行 purrdr revoke 加上它的 ID。",
    }
    GotIt {
        en: "Got It",
        zh_hant: "知道了",
    }
    ChatsWillBeHere {
        en: "Your chats will appear here",
        zh_hant: "聊天會出現在這裡",
    }
    ChatsComeLater {
        en: "This version can't show chats yet. They will come in a later version.",
        zh_hant: "這個版本還不能顯示聊天，之後的版本才會加入。",
    }
    NoHostsYet {
        en: "No hosts yet.",
        zh_hant: "還沒有主機。",
    }
    CheckingHost {
        en: "Checking…",
        zh_hant: "正在檢查…",
    }
    ThroughRelay {
        en: "Through a relay service",
        zh_hant: "經中繼服務",
    }
    CredentialsUnreadable {
        en: "Can't read the sign-in for this host. Unlock your system's password storage, then open Purrdr again.",
        zh_hant: "讀不到這台主機的登入資料。請解鎖系統的密碼儲存區，再重新開啟 Purrdr。",
    }
    CredentialsMissing {
        en: "The sign-in for this host is gone. Remove the host, then add it again.",
        zh_hant: "這台主機的登入資料不見了。請移除這台主機，再新增一次。",
    }
    RemovingHost {
        en: "Removing…",
        zh_hant: "正在移除…",
    }
    HostNotRemoved {
        en: "Couldn't remove this host. Unlock your system's password storage, then try again.",
        zh_hant: "沒有移除這台主機。請解鎖系統的密碼儲存區，再試一次。",
    }
    Rename {
        en: "Rename",
        zh_hant: "重新命名",
    }
    RenameHost {
        en: "Rename {name}",
        zh_hant: "重新命名 {name}",
    }
    Save {
        en: "Save",
        zh_hant: "儲存",
    }
    RemoveEllipsis {
        en: "Remove…",
        zh_hant: "移除…",
    }
    RemoveHostEllipsis {
        en: "Remove {name}…",
        zh_hant: "移除 {name}…",
    }
    Remove {
        en: "Remove",
        zh_hant: "移除",
    }
    AskToRemove {
        en: "Remove {name}?",
        zh_hant: "要移除 {name} 嗎？",
    }
    WhatRemovingDoes {
        en: "This computer will no longer be able to connect to it. If the host is offline, it may still list this computer.",
        zh_hant: "這台電腦將不能再連上它。如果主機離線，主機的裝置清單可能還會留著這台電腦。",
    }
}
