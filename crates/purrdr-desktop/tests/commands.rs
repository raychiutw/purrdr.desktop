mod support;

#[cfg(target_os = "macos")]
use gpui_kit::OwnedMenuItem;
use gpui_kit::{App, KeyBinding, OperatingSystem, TestAppContext};
#[cfg(not(target_os = "macos"))]
use gpui_kit::{Role, test::TestQueryExt as _};
use purrdr_desktop_testing::FakeChat;
use support::{Screen, add_host};

const CHAT: &str = "Refund retries, Idle, Studio Mac · payments";

const MAC_KEYS: &[&str] = &[
    "ctrl-cmd-f: FullScreen",
    "ctrl-cmd-s: ToggleSidebar",
    "ctrl-cmd-t: ToggleTerminal",
    "alt-cmd-h: HideOthers",
    "cmd-,: OpenSettings",
    "cmd-c: CopyText in Terminal",
    "cmd-f: SearchChats",
    "cmd-h: HidePurrdr",
    "cmd-m: Minimize",
    "cmd-q: Quit",
    "cmd-shift-n: AddHost",
    "cmd-v: PasteText in Terminal",
    "cmd-w: CloseWindow",
];

const OTHER_KEYS: &[&str] = &[
    "alt-f4: CloseWindow",
    "ctrl-,: OpenSettings",
    "ctrl-shift-b: ToggleSidebar",
    "ctrl-shift-c: CopyText in Terminal",
    "ctrl-shift-f: SearchChats",
    "ctrl-shift-n: AddHost",
    "ctrl-shift-q: Quit",
    "ctrl-shift-t: ToggleTerminal",
    "ctrl-shift-v: PasteText in Terminal",
    "ctrl-shift-w: CloseWindow",
    "f11: FullScreen",
    "f11: NoAction in Terminal",
];

const SHARED_KEYS: &[&str] = &[
    "alt-enter: NewLine in Composer > Input",
    "alt-enter: KeepComposing in Composer && composing > Input",
    "cmd-enter: KeepComposing in Composer && composing > Input",
    "ctrl-c: NoAction in Terminal",
    "ctrl-enter: KeepComposing in Composer && composing > Input",
    "ctrl-shift-tab: PreviousChat",
    "ctrl-tab: NextChat",
    "down: ChatDown in Chats",
    "down: ChatDown in Chats > Input",
    "down: KeepComposing in Composer && composing > Input",
    "end: LatestMessage",
    "end: NoAction in Terminal",
    "end: MoveEnd in Composer > Input",
    "end: LatestMessage in Composer && empty > Input",
    "end: KeepComposing in Composer && composing > Input",
    "enter: OpenChat in ChatList",
    "enter: KeepComposing in Composer && composing > Input",
    "escape: KeepComposing in Composer && composing > Input",
    "home: KeepComposing in Composer && composing > Input",
    "left: KeepComposing in Composer && composing > Input",
    "pagedown: PageDown",
    "pagedown: NoAction in Terminal",
    "pagedown: KeepComposing in Composer && composing > Input",
    "pageup: PageUp",
    "pageup: NoAction in Terminal",
    "pageup: KeepComposing in Composer && composing > Input",
    "right: KeepComposing in Composer && composing > Input",
    "shift-enter: KeepComposing in Composer && composing > Input",
    "shift-f10: NoAction in Terminal",
    "shift-tab: NoAction in Terminal",
    "shift-tab: PreviousField in Composer > Input",
    "shift-tab: KeepComposing in Composer && composing > Input",
    "tab: NoAction in Terminal",
    "tab: NextField in Composer > Input",
    "tab: KeepComposing in Composer && composing > Input",
    "up: ChatUp in Chats",
    "up: ChatUp in Chats > Input",
    "up: KeepComposing in Composer && composing > Input",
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

fn with_a_chat(cx: &mut TestAppContext) -> Screen<'_> {
    let mut screen = Screen::open(cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    let host = screen.computer.host.clone();
    host.shows([FakeChat::new("t1", "Refund retries")]);
    screen.settle();
    let main = screen.main;
    screen.step(main, |window, _| window.activate_window());
    screen
}

#[cfg(target_os = "macos")]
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

#[cfg(target_os = "macos")]
fn menu_bar(screen: &mut Screen) -> Vec<String> {
    screen.cx.run_until_parked();
    let menus = screen.cx.update(|cx| cx.get_menus()).unwrap_or_default();
    let lines = menus.into_iter().flat_map(|menu| {
        let name = format!("# {}", menu.name);
        std::iter::once(name).chain(menu.items.into_iter().map(item))
    });
    lines.collect()
}

#[cfg(not(target_os = "macos"))]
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

#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn the_menu_bar_offers_everything_in_order(cx: &mut TestAppContext) {
    let mut screen = with_a_chat(cx);
    let main = screen.main;
    screen.click_label(main, CHAT);
    assert_eq!(
        menu_bar(&mut screen),
        [
            "# Purrdr",
            "About Purrdr = purrdr::OpenAbout",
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
            "Add Host = purrdr::AddHost",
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
            "# View",
            "Show or Hide Sidebar = purrdr::ToggleSidebar",
            "Enter or Exit Full Screen = purrdr::FullScreen",
            "# Chat",
            "Search Chats = purrdr::SearchChats",
            "-",
            "Next Chat = purrdr::NextChat",
            "Previous Chat = purrdr::PreviousChat",
            "-",
            "Show Terminal = purrdr::ToggleTerminal",
            "Pin Chat = purrdr::TogglePin",
            "# Window",
            "Minimize = purrdr::Minimize",
            "Zoom = purrdr::Zoom",
            "# Help",
            "Purrdr Help = purrdr::OpenHelp",
            "Report a Problem = purrdr::ReportProblem",
        ]
    );
    screen.choose("Pin Chat");
    screen.choose("Show Terminal");
    let shown = menu_bar(&mut screen);
    assert!(shown.contains(&"Unpin Chat = purrdr::TogglePin".to_owned()));
    assert!(shown.contains(&"Show Conversation = purrdr::ToggleTerminal".to_owned()));
}

#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
fn the_window_menu_offers_what_can_be_done_now(cx: &mut TestAppContext) {
    let mut screen = Screen::open(cx);
    let shown = [
        ("Add Host", true),
        ("Search Chats", false),
        ("Show Terminal", false),
        ("Pin Chat", false),
        ("Settings…", true),
        ("Enter or Exit Full Screen", true),
        ("About Purrdr", true),
        ("Quit Purrdr", true),
    ]
    .map(|(name, works)| (name.to_owned(), works));
    assert_eq!(window_menu(&mut screen), shown);
}

#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
fn the_window_menu_follows_the_chat(cx: &mut TestAppContext) {
    let mut screen = with_a_chat(cx);
    let main = screen.main;
    let works = |screen: &mut Screen| {
        let items = window_menu(screen).into_iter();
        let works = items.filter_map(|(name, works)| works.then_some(name));
        works.skip(1).take(3).collect::<Vec<_>>()
    };
    assert_eq!(
        works(&mut screen),
        ["Search Chats", "Settings…", "Enter or Exit Full Screen"]
    );
    screen.click_label(main, CHAT);
    assert_eq!(
        works(&mut screen),
        ["Search Chats", "Show Terminal", "Pin Chat"]
    );
    screen.click(main, "menu");
    screen.click_label(main, "Pin Chat");
    screen.click(main, "show-terminal");
    assert_eq!(
        works(&mut screen),
        ["Search Chats", "Show Conversation", "Unpin Chat"]
    );
}
