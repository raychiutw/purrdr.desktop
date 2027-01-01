use crate::support;

use std::collections::HashSet;

use gpui_kit::{App, KeyBinding, OperatingSystem, OwnedMenuItem, TestAppContext};
use gpui_kit::{Role, test::TestQueryExt as _};
use purrdr_desktop::{
    AgentsToStop, Arrangement, COMMANDS, Chats, InFront, Now, OpenWindow, Opens, System, View,
    WindowMenuItem, Work, key_bindings, menu_bar as menu_bar_items,
    window_menu as window_menu_items,
};
use purrdr_desktop_core::{Blocked, Language, NewItems, Text, TextSize, Viewer};
use purrdr_desktop_testing::FakeChat;
use support::{Screen, add_host, strike};

const CHAT: &str = "Refund retries, Idle, Studio Mac";
const COMPOSER: &str = "Message Claude Code";

const NO_CHATS: Chats = Chats {
    any: false,
    any_needs_you: false,
    selected: false,
    selected_is_pinned: false,
    selected_is_muted: false,
    can_mark_unread: false,
    in_terminal: None,
    shows_conversation: false,
    tabs_blocked: None,
    is_only_a_terminal: false,
    workspace_blocked: None,
    can_open_window: false,
    can_show_layout: false,
    can_branch: false,
    has_hits: false,
    is_covered: false,
    text_size: TextSize::DEFAULT,
    can_attach: false,
    panel: None,
    can_reload_changes: false,
    can_step_file: (false, false),
    can_step_change: false,
    can_comment: false,
    can_list_comments: false,
};

const PINNED_AND_MUTED_IN_TERMINAL: Chats = Chats {
    any: true,
    any_needs_you: true,
    selected: true,
    selected_is_pinned: true,
    selected_is_muted: true,
    can_mark_unread: true,
    in_terminal: Some(true),
    shows_conversation: false,
    tabs_blocked: None,
    is_only_a_terminal: false,
    workspace_blocked: None,
    can_open_window: true,
    can_show_layout: true,
    can_branch: true,
    has_hits: false,
    is_covered: false,
    text_size: TextSize::DEFAULT,
    can_attach: false,
    panel: Some(true),
    can_reload_changes: false,
    can_step_file: (false, false),
    can_step_change: false,
    can_comment: false,
    can_list_comments: false,
};

const USUAL: View = View {
    has_sidebar: true,
    is_full_screen: false,
};

fn now(system: System, chats: Chats) -> Now {
    Now {
        system,
        chats,
        not_in_git: None,
        workspace: chats.selected.then(|| "payments".into()),
        arrangement: Arrangement::default(),
        view: USUAL,
        is_checking_version: false,
        in_front: InFront::Main,
        windows: vec![OpenWindow {
            viewer: Viewer::Main,
            name: "Purrdr".into(),
            is_in_front: true,
        }],
        can_reload: chats.any,
        can_copy: true,
        work: Work::default(),
        agents: AgentsToStop::default(),
        new_items: NewItems::default(),
    }
}

const MAC_KEYS: &[&str] = &[
    "ctrl-cmd-f: FullScreen",
    "ctrl-cmd-s: ToggleSidebar",
    "ctrl-cmd-t: ToggleTerminal",
    "alt-cmd-h: HideOthers",
    "alt-cmd-f: SearchChats",
    "cmd-+: LargerText",
    "alt-cmd-down: NextFile",
    "alt-cmd-i: ToggleChatPanel",
    "alt-cmd-up: PreviousFile",
    "ctrl-alt-down: NextChange",
    "ctrl-alt-down: NoAction in Terminal",
    "ctrl-alt-up: PreviousChange",
    "ctrl-alt-up: NoAction in Terminal",
    "cmd-,: OpenSettings",
    "cmd--: SmallerText",
    "cmd-0: DefaultTextSize",
    "cmd-=: LargerText",
    "cmd-?: OpenHelp",
    "cmd-c: CopyText in Terminal",
    "cmd-f: Find",
    "cmd-g: FindNext",
    "cmd-h: HidePurrdr",
    "cmd-m: Minimize",
    "cmd-n: NewChat",
    "cmd-q: Quit",
    "cmd-shift-a: AttachFiles",
    "cmd-r: Reload",
    "cmd-shift-g: FindPrevious",
    "cmd-shift-enter: ListComments",
    "cmd-shift-j: NextNeedingYou",
    "cmd-shift-k: CommentOnLine",
    "cmd-shift-n: AddHost",
    "cmd-v: PasteText in Terminal",
    "cmd-v: PasteText in NewDeviceCode",
    "cmd-w: CloseWindow",
    "cmd-down: EnterFolder in Folders",
    "cmd-up: LeaveFolder in Folders",
    "cmd-shift-o: OpenFirstFiles",
    "enter: RenameWithKey in FileList",
    "space: LookWithKey in FileList",
    "cmd-down: OpenWithKey in FileList",
    "cmd-up: GoUp in FileList",
    "cmd-backspace: DeleteFiles in FileList",
    "cmd-a: SelectAll in FileList",
    "cmd-o: OpenFile in FilesWindow",
    "cmd-y: QuickLookSelected in FilesWindow",
    "cmd-[: GoBack in FilesWindow",
    "cmd-]: GoForward in FilesWindow",
    "alt-cmd-s: DownloadFiles in FilesWindow",
    "alt-cmd-c: CopyFilePath in FilesWindow",
    "cmd-f: SearchFiles in FilesWindow",
    "cmd-s: SaveText in TextEditor",
    "cmd-shift-s: SaveTextAs in TextEditor",
    "cmd-=: BiggerTerminalText in Terminal",
    "cmd-+: BiggerTerminalText in Terminal",
    "cmd--: SmallerTerminalText in Terminal",
    "cmd-0: DefaultTerminalText in Terminal",
];

const OTHER_KEYS: &[&str] = &[
    "alt-f4: CloseWindow",
    "ctrl-+: LargerText",
    "ctrl-,: OpenSettings",
    "ctrl--: SmallerText",
    "ctrl--: NoAction in Terminal",
    "ctrl-0: DefaultTextSize",
    "ctrl-0: NoAction in Terminal",
    "ctrl-=: LargerText",
    "ctrl-=: NoAction in Terminal",
    "ctrl-f: Find",
    "ctrl-f: NoAction in Terminal",
    "ctrl-n: NewChat",
    "ctrl-n: NoAction in Terminal",
    "ctrl-shift-a: AttachFiles",
    "ctrl-pagedown: NextFile",
    "ctrl-pagedown: NoAction in Terminal",
    "ctrl-pageup: PreviousFile",
    "ctrl-pageup: NoAction in Terminal",
    "ctrl-r: Reload",
    "ctrl-r: NoAction in Terminal",
    "ctrl-shift-b: ToggleSidebar",
    "ctrl-shift-c: CopyText in Terminal",
    "ctrl-shift-f: SearchChats",
    "ctrl-shift-i: ToggleChatPanel",
    "ctrl-shift-j: NextNeedingYou",
    "ctrl-shift-k: CommentOnLine",
    "ctrl-shift-n: AddHost",
    "ctrl-shift-q: Quit",
    "ctrl-shift-t: ToggleTerminal",
    "ctrl-shift-v: PasteText in Terminal",
    "ctrl-v: PasteText in NewDeviceCode",
    "ctrl-shift-w: CloseWindow",
    "f3: FindNext",
    "f3: NoAction in Terminal",
    "shift-f3: FindPrevious",
    "shift-f3: NoAction in Terminal",
    "f5: Reload",
    "f5: NoAction in Terminal",
    "f7: NextChange",
    "f7: NoAction in Terminal",
    "shift-f7: PreviousChange",
    "shift-f7: NoAction in Terminal",
    "f11: FullScreen",
    "f11: NoAction in Terminal",
    "ctrl-down: EnterFolder in Folders",
    "ctrl-up: LeaveFolder in Folders",
    "ctrl-shift-o: OpenFirstFiles",
    "enter: OpenFile in FileList",
    "space: QuickLookSelected in FileList",
    "delete: DeleteFiles in FileList",
    "f2: RenameFile in FileList",
    "ctrl-a: SelectAll in FileList",
    "ctrl-shift-c: CopyFilePath in FileList",
    "alt-left: GoBack in FilesWindow",
    "alt-right: GoForward in FilesWindow",
    "alt-up: GoUp in FilesWindow",
    "ctrl-s: DownloadFiles in FilesWindow",
    "ctrl-f: SearchFiles in FilesWindow",
    "ctrl-s: SaveText in TextEditor",
    "ctrl-shift-s: SaveTextAs in TextEditor",
    "ctrl-shift-=: BiggerTerminalText in Terminal",
    "ctrl-shift-+: BiggerTerminalText in Terminal",
    "ctrl-+: BiggerTerminalText in Terminal",
    "ctrl-shift--: SmallerTerminalText in Terminal",
    "ctrl-shift-_: SmallerTerminalText in Terminal",
    "ctrl-_: SmallerTerminalText in Terminal",
    "ctrl-shift-0: DefaultTerminalText in Terminal",
    "ctrl-shift-): DefaultTerminalText in Terminal",
    "ctrl-): DefaultTerminalText in Terminal",
];

const SHARED_KEYS: &[&str] = &[
    "up: MoveInFiles in FileList",
    "shift-up: MoveInFiles in FileList",
    "down: MoveInFiles in FileList",
    "shift-down: MoveInFiles in FileList",
    "home: MoveInFiles in FileList",
    "home: NarrowestPanel in ChatPanelEdge",
    "shift-home: MoveInFiles in FileList",
    "end: MoveInFiles in FileList",
    "shift-end: MoveInFiles in FileList",
    "+: ZoomPictureIn in PictureViewer",
    "-: ZoomPictureOut in PictureViewer",
    "0: FitPicture in PictureViewer",
    "=: ZoomPictureIn in PictureViewer",
    "alt-down: MoveDown in ConnectionMethod",
    "alt-up: MoveUp in ConnectionMethod",
    "alt-enter: NewLine in Composer > Input",
    "alt-enter: KeepComposing in (Composer || FindBar) && composing > Input",
    "cmd-enter: KeepComposing in (Composer || FindBar) && composing > Input",
    "ctrl-c: NoAction in Terminal",
    "ctrl-enter: KeepComposing in (Composer || FindBar) && composing > Input",
    "ctrl-shift-tab: PreviousChat",
    "ctrl-tab: NextChat",
    "down: ChatDown in Chats",
    "down: ChatDown in Chats > Input",
    "down: FolderDown in Folders",
    "down: SessionDown in Sessions",
    "down: PaneBelow in Layout",
    "down: PictureDown in PictureViewer",
    "down: FileDown in ChangedFiles",
    "down: LineDown in Diff",
    "down: KeepComposing in (Composer || FindBar) && composing > Input",
    "end: LatestMessage",
    "end: WidestPanel in ChatPanelEdge",
    "end: NoAction in Terminal",
    "end: MoveEnd in Composer > Input",
    "end: LatestMessage in Composer && empty > Input",
    "end: KeepComposing in (Composer || FindBar) && composing > Input",
    "enter: OpenChat in ChatList",
    "enter: ResumeSession in Sessions",
    "enter: OpenPane in Layout",
    "enter: FindAfter in FindBar > Input",
    "enter: ShowFile in ChangedFiles",
    "enter: KeepComposing in (Composer || FindBar) && composing > Input",
    "escape: LeaveLayout in LayoutPage",
    "escape: CloseFinding in FindBar",
    "escape: CloseViewer in PictureViewer",
    "escape: HidePanel in ChatPanelOver",
    "escape: LeavePage in Diff",
    "escape: LeavePage in Page",
    "escape: CancelComment in ReviewComment > Input",
    "escape: KeepComposing in ReviewComment && composing > Input",
    "escape: KeepComposing in (Composer || FindBar) && composing > Input",
    "home: KeepComposing in (Composer || FindBar) && composing > Input",
    "left: LeaveFolder in Folders",
    "left: PaneToLeft in Layout",
    "left: PreviousPicture in PictureViewer",
    "left: WidenPanel in ChatPanelEdge",
    "left: KeepComposing in (Composer || FindBar) && composing > Input",
    "pagedown: PageDown",
    "pagedown: NoAction in Terminal",
    "pagedown: KeepComposing in (Composer || FindBar) && composing > Input",
    "pageup: PageUp",
    "pageup: NoAction in Terminal",
    "pageup: KeepComposing in (Composer || FindBar) && composing > Input",
    "right: EnterFolder in Folders",
    "right: PaneToRight in Layout",
    "right: NextPicture in PictureViewer",
    "right: NarrowPanel in ChatPanelEdge",
    "right: KeepComposing in (Composer || FindBar) && composing > Input",
    "shift-enter: FindBefore in FindBar",
    "shift-enter: KeepComposing in (Composer || FindBar) && composing > Input",
    "shift-f10: NoAction in Terminal",
    "shift-tab: NoAction in Terminal",
    "shift-tab: PreviousField in Composer > Input",
    "shift-tab: PreviousField in NewChat > Input",
    "shift-tab: KeepComposing in (Composer || FindBar) && composing > Input",
    "space: OpenPane in Layout",
    "space: QuickLookFile in FileCard",
    "space: NoAction in FileCardButtons",
    "space: ShowFile in ChangedFiles",
    "tab: NoAction in Terminal",
    "tab: NextField in Composer > Input",
    "tab: NextField in NewChat > Input",
    "tab: KeepComposing in (Composer || FindBar) && composing > Input",
    "up: ChatUp in Chats",
    "up: ChatUp in Chats > Input",
    "up: FolderUp in Folders",
    "up: SessionUp in Sessions",
    "up: PaneAbove in Layout",
    "up: PictureUp in PictureViewer",
    "up: FileUp in ChangedFiles",
    "up: LineUp in Diff",
    "up: KeepComposing in (Composer || FindBar) && composing > Input",
];

fn by_key(mut lines: Vec<String>) -> Vec<String> {
    lines.sort_by_key(|line| line.split(": ").next().unwrap_or_default().to_owned());
    lines
}

fn keys_on(system: &[&str]) -> Vec<String> {
    let lines = system.iter().chain(SHARED_KEYS);
    by_key(lines.map(|line| line.to_string()).collect())
}

fn described(binding: &KeyBinding) -> String {
    let keys = binding.keystrokes().iter();
    let keys: Vec<_> = keys.map(|key| key.unparse(OperatingSystem::Mac)).collect();
    let action = binding.action().name().rsplit("::").next();
    let place = binding.predicate();
    let place = place.map_or(String::new(), |place| format!(" in {place}"));
    format!("{}: {}{place}", keys.join(" "), action.unwrap_or_default())
}

fn is_ours(binding: &KeyBinding) -> bool {
    binding.action().name().starts_with("purrdr::")
}

fn listening(cx: &App) -> Vec<String> {
    let keymap = cx.key_bindings();
    let keymap = keymap.borrow();
    let ours = keymap.bindings().skip_while(|binding| !is_ours(binding));
    by_key(ours.map(described).collect())
}

fn with_a_chat(system: System, cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open_as(system, cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    screen
}

fn item(item: OwnedMenuItem) -> String {
    match item {
        OwnedMenuItem::Separator => "-".into(),
        OwnedMenuItem::Submenu(menu) => format!("{} >", menu.name),
        OwnedMenuItem::SystemMenu(menu) => format!("{} (system)", menu.name),
        OwnedMenuItem::Action {
            name,
            action,
            os_action,
            disabled,
            ..
        } => {
            let action = action.name().to_owned();
            let system = os_action.map_or("", |_| " (system)");
            let off = if disabled { " off" } else { "" };
            format!("{name} = {action}{system}{off}")
        }
    }
}

fn menu_bar(screen: &mut Screen) -> Vec<String> {
    screen.cx.run_until_parked();
    let menus = screen.cx.update(|cx| cx.get_menus()).unwrap_or_default();
    let lines = menus.into_iter().flat_map(|menu| {
        let name = format!("# {}", menu.name);
        std::iter::once(name).chain(menu.items.into_iter().map(item))
    });
    lines.collect()
}

fn window_menu(screen: &mut Screen) -> Vec<(String, bool)> {
    let main = screen.main;
    screen.click(main, "menu");
    let items = screen.step(main, |window, _| window.find_all_by_role(Role::MenuItem));
    screen.press("escape");
    let items = items.iter().map(|item| {
        let name = item.label().unwrap_or_default().to_owned();
        (name, item.disabled() != Some(true))
    });
    items.collect()
}

#[gpui_kit::test]
fn the_app_listens_for_these_keys(cx: &mut TestAppContext) {
    let screen = Screen::open(cx);
    let expected = if cfg!(target_os = "macos") {
        MAC_KEYS
    } else {
        OTHER_KEYS
    };
    assert_eq!(screen.cx.update(|cx| listening(cx)), keys_on(expected));
}

#[test]
fn each_system_has_its_own_keys() {
    let keys = |system| by_key(key_bindings(system).iter().map(described).collect());
    assert_eq!(keys(System::Mac), keys_on(MAC_KEYS));
    assert_eq!(keys(System::Windows), keys_on(OTHER_KEYS));
    assert_eq!(keys(System::Linux), keys_on(OTHER_KEYS));
}

#[test]
fn a_key_does_one_thing_in_one_place() {
    for system in System::ALL {
        let mut taken = HashSet::new();
        for binding in key_bindings(system) {
            let keys = binding.keystrokes().iter();
            let keys: Vec<_> = keys.map(|key| key.unparse(OperatingSystem::Mac)).collect();
            let place = binding.predicate().map(|place| place.to_string());
            let shown = described(&binding);
            assert!(taken.insert((keys, place)), "{system:?}:{shown}");
        }
    }
}

#[gpui_kit::test]
fn every_command_has_a_name_and_does_something(cx: &mut TestAppContext) {
    let screen = Screen::open(cx);
    let mut actions = HashSet::new();
    for command in COMMANDS {
        let name = command.name(&now(System::Mac, NO_CHATS));
        for system in System::ALL {
            for chats in [NO_CHATS, PINNED_AND_MUTED_IN_TERMINAL] {
                let usual = now(system, chats);
                let checking = Now {
                    is_checking_version: true,
                    ..now(system, chats)
                };
                for name in [command.name(&usual), command.name(&checking)] {
                    for language in [Language::English, Language::TraditionalChinese] {
                        assert!(!name.in_language(language).is_empty(), "{name:?}");
                    }
                }
            }
        }
        let Some(action) = command.action() else {
            assert!(
                matches!(
                    name,
                    Text::Services
                        | Text::ShowHost
                        | Text::SortBy
                        | Text::TerminalTabsStay
                        | Text::ReadOnlyInFilesMenu
                        | Text::TerminalTabs
                        | Text::NotInGit
                        | Text::WorkspaceNamed
                        | Text::CannotChangeWorkspace
                        | Text::WindowMenu
                        | Text::StopBackgroundAgents
                        | Text::OpenFilesWindow
                        | Text::OpenLoginShell
                        | Text::Find
                        | Text::NewMenu
                ),
                "{name:?}"
            );
            continue;
        };
        assert!(actions.insert(action.name()), "{name:?}");
        let edits = action.name().starts_with("input::");
        let works = screen.cx.update(|cx| cx.is_action_available(&*action));
        assert!(works || edits, "{name:?}");
        for system in System::ALL {
            for binding in command.key_bindings(system) {
                assert_eq!(binding.action().name(), action.name());
            }
        }
    }
}

#[test]
fn the_menu_bar_turns_off_what_cannot_be_done() {
    let off = |chats, in_front, can_copy| {
        let now = Now {
            in_front,
            can_copy,
            ..now(System::Mac, chats)
        };
        let menus = menu_bar_items(Language::English, &now).into_iter();
        let items = menus.flat_map(|menu| menu.owned().items);
        let off = items.filter_map(|item| match item {
            OwnedMenuItem::Action {
                name,
                disabled: true,
                ..
            } => Some(name),
            _ => None,
        });
        off.collect::<Vec<_>>()
    };
    let go = ["Back", "Forward", "Enclosing Folder", "Allowed Folders…"];
    let sizes = ["Make Text Bigger", "Make Text Smaller", "Default Size"];
    let in_chats = [
        "Next Chat",
        "Previous Chat",
        "Next Chat That Needs You",
        "Attach Files…",
        "Open in New Window",
        "Show Terminal",
        "Show Layout",
        "Pin Chat",
        "Mute Chat",
        "Mark as Unread",
        "Rename Tab…",
        "New Worktree…",
        "Close Tab…",
        "Rename Workspace…",
        "Close Workspace…",
    ];
    assert_eq!(
        off(NO_CHATS, InFront::Main, true),
        [
            &["New Chat", "Show Chat Panel", "Reload"][..],
            &sizes,
            &go,
            &in_chats
        ]
        .concat()
    );
    assert_eq!(
        off(PINNED_AND_MUTED_IN_TERMINAL, InFront::Main, true),
        [
            &["New Chat"][..],
            &sizes,
            &go,
            &["Attach Files…", "Workspace “payments”"]
        ]
        .concat()
    );
    assert_eq!(
        off(PINNED_AND_MUTED_IN_TERMINAL, InFront::Main, false),
        [
            &["New Chat", "Copy"][..],
            &sizes,
            &go,
            &["Attach Files…", "Workspace “payments”"]
        ]
        .concat()
    );
    assert_eq!(
        off(PINNED_AND_MUTED_IN_TERMINAL, InFront::Chat, true),
        [
            "New Chat",
            "Hide Chat Panel",
            "Make Text Bigger",
            "Make Text Smaller",
            "Default Size",
            "Back",
            "Forward",
            "Enclosing Folder",
            "Allowed Folders…",
            "Next Chat",
            "Previous Chat",
            "Next Chat That Needs You",
            "Attach Files…",
            "Open in New Window",
            "Workspace “payments”",
        ]
    );
    assert_eq!(
        off(PINNED_AND_MUTED_IN_TERMINAL, InFront::Settings, true),
        [
            "New Chat",
            "Hide Chat Panel",
            "Make Text Bigger",
            "Make Text Smaller",
            "Default Size",
            "Enter Full Screen",
            "Back",
            "Forward",
            "Enclosing Folder",
            "Allowed Folders…",
            "Next Chat",
            "Previous Chat",
            "Next Chat That Needs You",
            "Attach Files…",
            "Open in New Window",
            "Show Conversation",
            "Show Layout",
            "Unpin Chat",
            "Unmute Chat",
            "Mark as Unread",
            "Rename Tab…",
            "New Worktree…",
            "Close Tab…",
            "Workspace “payments”",
            "Rename Workspace…",
            "Close Workspace…",
            "Minimize",
            "Zoom",
        ]
    );
    assert_eq!(
        off(PINNED_AND_MUTED_IN_TERMINAL, InFront::Nothing, false),
        [
            "New Chat",
            "Close Window",
            "Copy",
            "Hide Sidebar",
            "Hide Chat Panel",
            "Reload",
            "Make Text Bigger",
            "Make Text Smaller",
            "Default Size",
            "Enter Full Screen",
            "Back",
            "Forward",
            "Enclosing Folder",
            "Allowed Folders…",
            "Next Chat",
            "Previous Chat",
            "Next Chat That Needs You",
            "Attach Files…",
            "Open in New Window",
            "Show Conversation",
            "Show Layout",
            "Unpin Chat",
            "Unmute Chat",
            "Mark as Unread",
            "Rename Tab…",
            "New Worktree…",
            "Close Tab…",
            "Workspace “payments”",
            "Rename Workspace…",
            "Close Workspace…",
            "Minimize",
            "Zoom",
        ]
    );
}

#[test]
fn the_window_menu_knows_what_can_be_done() {
    fn lines(items: &[WindowMenuItem], indent: &str) -> Vec<String> {
        let mut shown = Vec::new();
        for item in items {
            let name = &item.name;
            let off = if item.usable { "" } else { " off" };
            shown.extend(item.starts_group.then(|| format!("{indent}-")));
            match &item.opens {
                Opens::Action(action) => {
                    shown.push(format!("{indent}{name} = {}{off}", action.name()));
                }
                Opens::Choice { action, is_chosen } => {
                    let mark = if *is_chosen { "✓ " } else { "" };
                    shown.push(format!("{indent}{mark}{name} = {}", action.name()));
                }
                Opens::Nothing => shown.push(format!("{indent}{name}{off}")),
                Opens::Menu(_) if !item.usable => shown.push(format!("{indent}{name} >{off}")),
                Opens::Menu(items) => {
                    shown.push(format!("{indent}{name} >"));
                    shown.extend(lines(items, "  "));
                }
            }
        }
        shown
    }
    let shown = |chats| {
        lines(
            &window_menu_items(Language::English, &now(System::Linux, chats)),
            "",
        )
    };
    assert_eq!(
        shown(NO_CHATS),
        [
            "New Chat = purrdr::NewChat off",
            "Add Host… = purrdr::AddHost",
            "Open Files Window > off",
            "Open Login Shell > off",
            "-",
            "Chat >",
            "  Find in Conversation… = purrdr::Find off",
            "  Search Chats = purrdr::SearchChats off",
            "  -",
            "  Next Chat = purrdr::NextChat off",
            "  Previous Chat = purrdr::PreviousChat off",
            "  Next Chat That Needs You = purrdr::NextNeedingYou off",
            "  -",
            "  Attach Files… = purrdr::AttachFiles off",
            "  Open in New Window = purrdr::OpenInNewWindow off",
            "  Show Terminal = purrdr::ToggleTerminal off",
            "  Show Layout = purrdr::ShowLayout off",
            "  Changes >",
            "  Reload Changes = purrdr::ReloadChanges off",
            "  -",
            "  Next File = purrdr::NextFile off",
            "  Previous File = purrdr::PreviousFile off",
            "  Next Change = purrdr::NextChange off",
            "  Previous Change = purrdr::PreviousChange off",
            "  -",
            "  Comment on Line… = purrdr::CommentOnLine off",
            "  Send Comments… = purrdr::ListComments off",
            "  -",
            "  Pin Chat = purrdr::TogglePin off",
            "  Mute Chat = purrdr::ToggleMute off",
            "  Mark as Unread = purrdr::MarkUnread off",
            "  -",
            "  Rename Tab… = purrdr::RenameTab off",
            "  New Worktree… = purrdr::NewWorktree off",
            "  Close Tab… = purrdr::CloseTab off",
            "  -",
            "  Rename Workspace… = purrdr::RenameWorkspace off",
            "  Close Workspace… = purrdr::CloseWorkspace off",
            "Show Chat Panel = purrdr::ToggleChatPanel off",
            "Reload = purrdr::Reload off",
            "Make Text Bigger = purrdr::LargerText off",
            "Make Text Smaller = purrdr::SmallerText off",
            "Default Size = purrdr::DefaultTextSize off",
            "Sort By > off",
            "Show Host > off",
            "-",
            "Enter Full Screen = purrdr::FullScreen",
            "Window >",
            "  Minimize = purrdr::Minimize",
            "  -",
            "  ✓ Purrdr = purrdr::ShowWindow",
            "-",
            "Help >",
            "  Purrdr Help = purrdr::OpenHelp",
            "  -",
            "  Contact Support… = purrdr::ContactSupport",
            "  Report a Problem… = purrdr::ReportProblem",
            "  Export Diagnostic Log… = purrdr::ExportLog",
            "  -",
            "  Check for Updates = purrdr::CheckForUpdates",
            "Settings = purrdr::OpenSettings",
            "About Purrdr = purrdr::OpenAbout",
            "Quit Purrdr = purrdr::Quit",
        ]
    );
    assert_eq!(
        shown(PINNED_AND_MUTED_IN_TERMINAL)[5..39],
        [
            "Chat >",
            "  Find in Conversation… = purrdr::Find off",
            "  Search Chats = purrdr::SearchChats",
            "  -",
            "  Next Chat = purrdr::NextChat",
            "  Previous Chat = purrdr::PreviousChat",
            "  Next Chat That Needs You = purrdr::NextNeedingYou",
            "  -",
            "  Attach Files… = purrdr::AttachFiles off",
            "  Open in New Window = purrdr::OpenInNewWindow",
            "  Show Conversation = purrdr::ToggleTerminal",
            "  Show Layout = purrdr::ShowLayout",
            "  Changes >",
            "  Reload Changes = purrdr::ReloadChanges off",
            "  -",
            "  Next File = purrdr::NextFile off",
            "  Previous File = purrdr::PreviousFile off",
            "  Next Change = purrdr::NextChange off",
            "  Previous Change = purrdr::PreviousChange off",
            "  -",
            "  Comment on Line… = purrdr::CommentOnLine off",
            "  Send Comments… = purrdr::ListComments off",
            "  -",
            "  Unpin Chat = purrdr::TogglePin",
            "  Unmute Chat = purrdr::ToggleMute",
            "  Mark as Unread = purrdr::MarkUnread",
            "  -",
            "  Rename Tab… = purrdr::RenameTab",
            "  New Worktree… = purrdr::NewWorktree",
            "  Close Tab… = purrdr::CloseTab",
            "  -",
            "  Workspace “payments” off",
            "  Rename Workspace… = purrdr::RenameWorkspace",
            "  Close Workspace… = purrdr::CloseWorkspace",
        ]
    );
    let only_watching = Chats {
        tabs_blocked: Some(Blocked::ReadOnly),
        workspace_blocked: Some(Blocked::ReadOnly),
        can_branch: false,
        ..PINNED_AND_MUTED_IN_TERMINAL
    };
    assert_eq!(
        shown(only_watching)[31..41],
        [
            "  -",
            "  This Computer Can Only Watch off",
            "  Rename Tab… = purrdr::RenameTab off",
            "  New Worktree… = purrdr::NewWorktree off",
            "  Close Tab… = purrdr::CloseTab off",
            "  -",
            "  Workspace “payments” off",
            "  This Computer Can Only Watch off",
            "  Rename Workspace… = purrdr::RenameWorkspace off",
            "  Close Workspace… = purrdr::CloseWorkspace off",
        ]
    );
}

#[test]
fn a_menu_says_what_will_happen_now() {
    let shown = |system, language, view| {
        let now = Now {
            view,
            ..now(system, NO_CHATS)
        };
        let names = match system {
            System::Mac => {
                let menus = menu_bar_items(language, &now).into_iter();
                let items = menus.flat_map(|menu| menu.owned().items);
                let names = items.filter_map(|item| match item {
                    OwnedMenuItem::Action { name, .. } => Some(name),
                    _ => None,
                });
                names.collect::<Vec<_>>()
            }
            _ => {
                let items = window_menu_items(language, &now);
                let names = items.iter().map(|item| item.name.to_string());
                names.collect()
            }
        };
        let changing = [
            "Sidebar",
            "Full Screen",
            "Add Host",
            "Settings",
            "側邊欄",
            "全螢幕",
            "新增主機",
            "設定",
        ];
        let names = names.into_iter();
        names
            .filter(|name| changing.iter().any(|part| name.contains(part)))
            .collect::<Vec<_>>()
    };
    let filled = View {
        has_sidebar: false,
        is_full_screen: true,
    };
    let (english, chinese) = (Language::English, Language::TraditionalChinese);
    assert_eq!(
        shown(System::Mac, english, USUAL),
        [
            "Settings…",
            "Add Host…",
            "Hide Sidebar",
            "Enter Full Screen"
        ]
    );
    assert_eq!(
        shown(System::Mac, english, filled),
        ["Settings…", "Add Host…", "Show Sidebar", "Exit Full Screen"]
    );
    assert_eq!(
        shown(System::Mac, chinese, USUAL),
        ["設定⋯", "新增主機⋯", "隱藏側邊欄", "進入全螢幕"]
    );
    assert_eq!(
        shown(System::Mac, chinese, filled),
        ["設定⋯", "新增主機⋯", "顯示側邊欄", "離開全螢幕"]
    );
    for system in [System::Windows, System::Linux] {
        assert_eq!(
            shown(system, english, USUAL),
            ["Add Host…", "Enter Full Screen", "Settings"]
        );
        assert_eq!(
            shown(system, chinese, filled),
            ["新增主機…", "離開全螢幕", "設定"]
        );
    }
}

#[gpui_kit::test]
fn the_menu_bar_follows_the_window(cx: &mut TestAppContext) {
    let mut screen = with_a_chat(System::Mac, cx);
    screen.choose("Hide Sidebar");
    screen.choose("Show Sidebar");
    screen.choose("Enter Full Screen");
    screen.choose("Exit Full Screen");
    assert!(screen.can_choose("Enter Full Screen"));
}

#[gpui_kit::test]
fn the_menu_bar_offers_everything_in_order(cx: &mut TestAppContext) {
    let mut screen = with_a_chat(System::Mac, cx);
    let main = screen.main;
    screen.click_label(main, CHAT);
    assert_eq!(
        menu_bar(&mut screen),
        [
            "# Purrdr",
            "About Purrdr = purrdr::OpenAbout",
            "Check for Updates… = purrdr::CheckForUpdates",
            "-",
            "Settings… = purrdr::OpenSettings",
            "-",
            "Services (system)",
            "-",
            "Hide Purrdr = purrdr::HidePurrdr",
            "Hide Others = purrdr::HideOthers",
            "Show All = purrdr::ShowAll",
            "-",
            "Quit Purrdr = purrdr::Quit",
            "# File",
            "New Chat = purrdr::NewChat",
            "-",
            "Add Host… = purrdr::AddHost",
            "-",
            "Open Files Window >",
            "Open Login Shell >",
            "-",
            "Close Window = purrdr::CloseWindow",
            "# Edit",
            "Undo = input::Undo (system)",
            "Redo = input::Redo (system)",
            "-",
            "Cut = input::Cut (system)",
            "Copy = input::Copy (system) off",
            "Paste = input::Paste (system)",
            "Select All = input::SelectAll (system)",
            "-",
            "Find >",
            "# View",
            "Hide Sidebar = purrdr::ToggleSidebar",
            "Show Chat Panel = purrdr::ToggleChatPanel",
            "-",
            "Reload = purrdr::Reload",
            "-",
            "Make Text Bigger = purrdr::LargerText",
            "Make Text Smaller = purrdr::SmallerText",
            "Default Size = purrdr::DefaultTextSize off",
            "-",
            "Show Host >",
            "Sort By >",
            "-",
            "Enter Full Screen = purrdr::FullScreen",
            "# Go",
            "Back = purrdr::GoBack off",
            "Forward = purrdr::GoForward off",
            "Enclosing Folder = purrdr::GoUp off",
            "-",
            "Allowed Folders… = purrdr::SeeAllowedFolders off",
            "# Chat",
            "Next Chat = purrdr::NextChat",
            "Previous Chat = purrdr::PreviousChat",
            "Next Chat That Needs You = purrdr::NextNeedingYou off",
            "-",
            "Attach Files… = purrdr::AttachFiles",
            "Open in New Window = purrdr::OpenInNewWindow",
            "Show Terminal = purrdr::ToggleTerminal",
            "Show Layout = purrdr::ShowLayout",
            "Changes >",
            "-",
            "Pin Chat = purrdr::TogglePin",
            "Mute Chat = purrdr::ToggleMute",
            "Mark as Unread = purrdr::MarkUnread",
            "-",
            "Rename Tab… = purrdr::RenameTab",
            "New Worktree… = purrdr::NewWorktree",
            "Close Tab… = purrdr::CloseTab",
            "-",
            "Workspace “payments” = zed::NoAction off",
            "Rename Workspace… = purrdr::RenameWorkspace",
            "Close Workspace… = purrdr::CloseWorkspace",
            "# Window",
            "Minimize = purrdr::Minimize",
            "Zoom = purrdr::Zoom",
            "-",
            "Purrdr = purrdr::ShowWindow",
            "-",
            "Bring All to Front = purrdr::BringAllToFront",
            "# Help",
            "Purrdr Help = purrdr::OpenHelp",
            "-",
            "Contact Support… = purrdr::ContactSupport",
            "Report a Problem… = purrdr::ReportProblem",
            "Export Diagnostic Log… = purrdr::ExportLog",
        ]
    );
    screen.choose("Pin Chat");
    screen.choose("Mute Chat");
    screen.choose("Show Terminal");
    let shown = menu_bar(&mut screen);
    assert!(shown.contains(&"Unpin Chat = purrdr::TogglePin".to_owned()));
    assert!(shown.contains(&"Unmute Chat = purrdr::ToggleMute".to_owned()));
    assert!(shown.contains(&"Show Conversation = purrdr::ToggleTerminal".to_owned()));
}

#[test]
fn finding_has_its_own_menu_on_a_mac() {
    let shown = |chats| {
        let menus = menu_bar_items(Language::English, &now(System::Mac, chats));
        let mut items = menus.into_iter().flat_map(|menu| menu.owned().items);
        let find = items.find_map(|item| match item {
            OwnedMenuItem::Submenu(menu) if menu.name == "Find" => Some(menu.items),
            _ => None,
        });
        let items = find.expect("尋找選單").into_iter();
        items.map(item).collect::<Vec<_>>()
    };
    let reading = Chats {
        in_terminal: Some(false),
        shows_conversation: true,
        has_hits: true,
        ..PINNED_AND_MUTED_IN_TERMINAL
    };
    assert_eq!(
        shown(reading),
        [
            "Find… = purrdr::Find",
            "Find Next = purrdr::FindNext",
            "Find Previous = purrdr::FindPrevious",
            "-",
            "Search Chats = purrdr::SearchChats",
        ]
    );
    let without_hits = Chats {
        has_hits: false,
        is_covered: false,
        ..reading
    };
    assert_eq!(
        shown(without_hits),
        [
            "Find… = purrdr::Find",
            "Find Next = purrdr::FindNext off",
            "Find Previous = purrdr::FindPrevious off",
            "-",
            "Search Chats = purrdr::SearchChats",
        ]
    );
    assert_eq!(
        shown(PINNED_AND_MUTED_IN_TERMINAL),
        [
            "Find… = purrdr::Find off",
            "Find Next = purrdr::FindNext off",
            "Find Previous = purrdr::FindPrevious off",
            "-",
            "Search Chats = purrdr::SearchChats",
        ]
    );
}

#[gpui_kit::test]
fn the_window_menu_offers_what_can_be_done_now(cx: &mut TestAppContext) {
    let mut screen = Screen::open_as(System::Linux, cx);
    let shown = [
        ("New Chat", false),
        ("Add Host…", true),
        ("Open Files Window", false),
        ("Open Login Shell", false),
        ("Chat", true),
        ("Show Chat Panel", false),
        ("Reload", false),
        ("Make Text Bigger", false),
        ("Make Text Smaller", false),
        ("Default Size", false),
        ("Sort By", false),
        ("Show Host", false),
        ("Enter Full Screen", true),
        ("Window", true),
        ("Help", true),
        ("Settings", true),
        ("About Purrdr", true),
        ("Quit Purrdr", true),
    ]
    .map(|(name, works)| (name.to_owned(), works));
    assert_eq!(window_menu(&mut screen), shown);
}

#[gpui_kit::test]
fn the_window_menu_follows_the_chat(cx: &mut TestAppContext) {
    let mut screen = with_a_chat(System::Windows, cx);
    let main = screen.main;
    let works = |screen: &mut Screen| {
        screen.click(main, "menu");
        screen.press("down down down down down right");
        let items = screen.step(main, |window, _| window.find_all_by_role(Role::MenuItem));
        screen.press("escape");
        screen.press("escape");
        let items = items.iter().filter(|item| item.disabled() != Some(true));
        let names = items.map(|item| item.label().unwrap_or_default().to_owned());
        names
            .filter(|name| {
                name.contains("Chat")
                    || name.contains("Tab")
                    || name.contains("Terminal")
                    || name.contains("Conversation")
                    || name.contains("Unread")
                    || name.contains("Layout")
                    || name.contains("Worktree")
                    || name.contains("Workspace")
            })
            .collect::<HashSet<_>>()
    };
    let names = |groups: &[&[&str]]| {
        let names = groups.concat().into_iter();
        names.map(str::to_owned).collect::<HashSet<_>>()
    };
    let always = [
        "New Chat",
        "Search Chats",
        "Chat",
        "Next Chat",
        "Previous Chat",
    ];
    assert_eq!(works(&mut screen), names(&[&always]));
    screen.click_label(main, CHAT);
    let with_a_chat = [
        "Find in Conversation…",
        "Show Chat Panel",
        "Show Terminal",
        "Show Layout",
        "Pin Chat",
        "Mute Chat",
        "Mark as Unread",
        "Rename Tab…",
        "New Worktree…",
        "Close Tab…",
        "Rename Workspace…",
        "Close Workspace…",
    ];
    assert_eq!(works(&mut screen), names(&[&always, &with_a_chat]));
    let (pin, mute) = (
        "down down down down down down down down down enter",
        "down down down down down down down down down down enter",
    );
    for keys in [pin, mute] {
        screen.click(main, "menu");
        screen.press("down down down down down right");
        screen.press(keys);
    }
    screen.click(main, "show-terminal");
    let in_the_terminal = [
        "Show Chat Panel",
        "Make Terminal Text Bigger",
        "Make Terminal Text Smaller",
        "Terminal Colors…",
        "Show Conversation",
        "Show Layout",
        "Unpin Chat",
        "Unmute Chat",
        "Mark as Unread",
        "Rename Tab…",
        "New Worktree…",
        "Close Tab…",
        "Rename Workspace…",
        "Close Workspace…",
    ];
    assert_eq!(works(&mut screen), names(&[&always, &in_the_terminal]));
}

#[gpui_kit::test]
fn a_chat_can_be_muted_with_the_keyboard(cx: &mut TestAppContext) {
    let mut screen = with_a_chat(System::Linux, cx);
    let main = screen.main;
    screen.click_label(main, CHAT);
    for _ in 0..20 {
        screen.press("tab");
        if screen.find(main, "menu").focused() == Some(true) {
            break;
        }
    }
    strike(&mut screen, "enter");
    screen.press("down down down down down right");
    screen.press("down down down down down down down down down down enter");
    assert!(screen.shows(main, "Refund retries, Idle, Muted, Studio Mac"));
}

#[gpui_kit::test]
fn the_open_chat_can_be_marked_unread_from_the_menu(cx: &mut TestAppContext) {
    const UNREAD: &str = "Refund retries, Unread, Idle, Studio Mac";
    let mut screen = with_a_chat(System::Mac, cx);
    let main = screen.main;
    screen.click_label(main, CHAT);
    screen.choose("Mark as Unread");
    assert!(screen.shows(main, UNREAD));
    let shown = menu_bar(&mut screen);
    assert!(shown.contains(&"Mark as Unread = purrdr::MarkUnread off".to_owned()));
    screen.click_label(main, UNREAD);
    assert!(screen.shows(main, CHAT));
}

fn opens_what_needs_you_with(keys: &str, system: System, cx: &mut TestAppContext) {
    let mut screen = with_a_chat(system, cx);
    let main = screen.main;
    let host = screen.computer.host.clone();
    let waiting = |tab, name| FakeChat::new(tab, name).status("blocked");
    host.shows([waiting("t2", "Invoices"), waiting("t3", "Deploy")]);
    screen.settle();
    for opened in ["Invoices", "Deploy", "Invoices"] {
        screen.press(keys);
        assert_eq!(screen.find(main, "chat-title").label(), Some(opened));
        assert_eq!(screen.look_up(COMPOSER).focused(), Some(true));
        screen.click(main, "search-chats");
    }
}

#[gpui_kit::test]
fn a_mac_opens_the_next_chat_that_needs_you_with_its_keys(cx: &mut TestAppContext) {
    opens_what_needs_you_with("shift-cmd-j", System::Mac, cx);
}

#[gpui_kit::test]
fn other_systems_open_the_next_chat_that_needs_you_with_theirs(cx: &mut TestAppContext) {
    opens_what_needs_you_with("ctrl-shift-j", System::Linux, cx);
}
