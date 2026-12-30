use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::{Root, TextSelection};
use gpui_kit::component::input::{AnyInputState, InputState, TextareaState};
use gpui_kit::component::{WindowExt as _, set_locale};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyWindowHandle, App, Context, Entity, Global, QuitMode, WeakEntity, Window, WindowBounds,
    WindowOptions, px, size,
};
use purrdr_desktop_core::{
    Action, AddingHost, ChatKey, Columns, Content, Desktop, HostId, Language, LoginItemStatus,
    Notification, NotificationTag, OpenedAgain, Place, SettingsPage, State, Step, Text,
    VersionCheck, WindowPlacement,
};

use crate::arrangement::Arrangement;
use crate::commands::{self, Arrange, Chats, InFront, Now, OpenHosts, View};
use crate::conversation_view::ConversationView;
use crate::keys::{self, LatestMessage, PageDown, PageUp};
use crate::login_item::{self, LoginItem, LoginItemAnswer, LoginItemNews};
use crate::main_window::MainWindow;
use crate::notifier::{Clicks, Notifier, Permission, Permissions, Sounds, Withdrawn};
use crate::parts::{Words, window_options};
use crate::settings_window::SettingsWindow;
use crate::system::{self, System, habits};
use crate::terminal_view::TerminalView;
use crate::tray::{self, Tray, TrayChoice, TrayEvent, TrayEvents, TrayLook, TrayPresence};
use crate::{closing, dock, layout, placement, system_message, theme};

const LETTING_GO: Duration = Duration::from_millis(150);
const WITHDRAWING: Duration = Duration::from_secs(5);
const CLEARING_NOTIFICATIONS: Duration = Duration::from_secs(1);
const TRAY_COMES_AFTER_LOGIN: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opening {
    ByHand,
    AtLogin,
}

impl Opening {
    pub fn of_this_run() -> Self {
        if login_item::opened_at_login() {
            Self::AtLogin
        } else {
            Self::ByHand
        }
    }
}

struct Shell {
    desktop: Entity<Desktop>,
    notifier: Rc<dyn Notifier>,
    login_item: Rc<dyn LoginItem>,
    unanswered_turns: usize,
    main: Option<AnyWindowHandle>,
    opens_main: bool,
    then_opens_settings: bool,
    looked_at: Option<Columns>,
    view: Option<WeakEntity<MainWindow>>,
    settings: Option<AnyWindowHandle>,
    searches: bool,
    can_copy: bool,
    view_of_main: View,
    moved: Option<WindowPlacement>,
    left_at: Option<(ChatKey, Option<Place>)>,
    tray: Rc<dyn Tray>,
    tray_look: Option<TrayLook>,
    dock_number: usize,
    quits_without_tray: bool,
    waits_for_tray: bool,
    is_quitting: bool,
    explains_closing: bool,
}

impl Global for Shell {}

pub fn start_as(
    system: System,
    opening: Opening,
    mut desktop: Desktop,
    notifier: Rc<dyn Notifier>,
    tray: Rc<dyn Tray>,
    login_item: Rc<dyn LoginItem>,
    cx: &mut App,
) {
    system::run_as(system, cx);
    cx.set_quit_mode(QuitMode::Explicit);
    gpui_kit::init(cx);
    let mut shown = desktop.state().clone();
    let updates = desktop.take_updates();
    let desktop = cx.new(|_| desktop);
    cx.set_global(Shell {
        desktop: desktop.clone(),
        notifier: notifier.clone(),
        login_item: login_item.clone(),
        unanswered_turns: 0,
        main: None,
        opens_main: false,
        then_opens_settings: false,
        looked_at: None,
        view: None,
        settings: None,
        searches: false,
        can_copy: false,
        view_of_main: View {
            has_sidebar: true,
            is_full_screen: false,
        },
        moved: None,
        left_at: None,
        tray: tray.clone(),
        tray_look: None,
        dock_number: 0,
        quits_without_tray: false,
        waits_for_tray: false,
        is_quitting: false,
        explains_closing: false,
    });
    show_choices(&shown, cx);
    follow(&*notifier, cx);
    follow_login_item(&*login_item, cx);
    login_item.look_up();
    listen_to_tray(&*tray, cx);
    show_tray(cx);
    if habits(cx).has_dock_number {
        notifier.look_up_permission();
    }
    cx.observe(&desktop, move |desktop, cx| {
        let state = desktop.read(cx).state().clone();
        if (state.language, state.appearance) != (shown.language, shown.appearance) {
            show_choices(&state, cx);
        } else if Chats::of(&state) != Chats::of(&shown)
            || Arrangement::of(&state) != Arrangement::of(&shown)
            || commands::workspace_in_front(&state) != commands::workspace_in_front(&shown)
            || state.version_check != shown.version_check
        {
            show_menus(cx);
        }
        if !cx.global::<Shell>().is_quitting {
            notify(&shown, &state, &*notifier);
        }
        shown = state;
        keep_tray(cx);
        keep_dock_number(cx);
    })
    .detach();
    if let Some(mut updates) = updates {
        cx.spawn(async move |cx| {
            while let Some(update) = updates.next().await {
                desktop.update(cx, |desktop, cx| {
                    desktop.receive(update);
                    cx.notify();
                });
            }
        })
        .detach();
    }
    listen(cx);
    match opening {
        Opening::ByHand => open_main_window(cx),
        Opening::AtLogin => wait_for_tray(cx),
    }
}

fn follow(notifier: &dyn Notifier, cx: &mut App) {
    let (clicks, clicked) = Clicks::new();
    let (permissions, learned) = Permissions::new();
    let (sounds, learned_sound) = Sounds::new();
    notifier.listen(clicks, permissions, sounds);
    cx.spawn(async move |cx| {
        while let Ok(has_sound) = learned_sound.recv().await {
            cx.update(|cx| apply(Action::LearnNotificationSound(has_sound), cx));
        }
    })
    .detach();
    cx.spawn(async move |cx| {
        while let Ok(permission) = learned.recv().await {
            let learned = match permission {
                Permission::ToNotify(permission) => Action::LearnNotificationPermission(permission),
                Permission::DockNumberIsBlocked(is) => Action::LearnDockNumberIsBlocked(is),
            };
            cx.update(|cx| apply(learned, cx));
        }
    })
    .detach();
    cx.spawn(async move |cx| {
        while let Ok(tag) = clicked.recv().await {
            cx.update(|cx| open_notification(tag, cx));
        }
    })
    .detach();
}

fn follow_login_item(login_item: &dyn LoginItem, cx: &mut App) {
    let (news, learned) = LoginItemNews::new();
    login_item.listen(news);
    cx.spawn(async move |cx| {
        while let Ok(answer) = learned.recv().await {
            cx.update(|cx| learn_login_item(answer, cx));
        }
    })
    .detach();
}

fn learn_login_item(answer: LoginItemAnswer, cx: &mut App) {
    let unanswered = &mut cx.global_mut::<Shell>().unanswered_turns;
    let status = match answer {
        LoginItemAnswer::Found(status) => status,
        LoginItemAnswer::Turned(status) => {
            *unanswered -= 1;
            status
        }
    };
    if *unanswered == 0 {
        apply(Action::LearnLoginItem(status), cx);
    }
}

pub fn open_at_login(on: bool, cx: &mut App) {
    let wanted = if on {
        LoginItemStatus::On
    } else {
        LoginItemStatus::Off
    };
    apply_later(Action::LearnLoginItem(wanted), cx);
    let shell = cx.global_mut::<Shell>();
    shell.unanswered_turns += 1;
    shell.login_item.turn(on);
}

fn open_notification(tag: NotificationTag, cx: &mut App) {
    let shell = cx.global::<Shell>();
    let is_about_host = shell.desktop.read(cx).state().host_of(&tag).is_some();
    let has_main = shell.main.is_some();
    apply(Action::OpenNotification(tag), cx);
    if is_about_host && has_main {
        open_settings(cx);
        cx.activate(true);
    } else {
        cx.global_mut::<Shell>().then_opens_settings = is_about_host;
        come_forward(cx);
    }
}

fn listen_to_tray(tray: &dyn Tray, cx: &mut App) {
    let (events, happened) = TrayEvents::new();
    tray.listen(events);
    cx.spawn(async move |cx| {
        while let Ok(event) = happened.recv().await {
            cx.update(|cx| match event {
                TrayEvent::Picked(choice) => choose_in_tray(choice, cx),
                TrayEvent::AskedAgain => follow_tray(cx),
            });
        }
    })
    .detach();
}

fn choose_in_tray(choice: TrayChoice, cx: &mut App) {
    match choice {
        TrayChoice::Chat(chat) => {
            apply(Action::OpenChat(chat), cx);
            come_forward(cx);
        }
        TrayChoice::OpenPurrdr => come_forward(cx),
        TrayChoice::Settings => {
            open_settings(cx);
            cx.activate(true);
        }
        TrayChoice::Quit => quit(cx),
    }
}

pub fn quit(cx: &mut App) {
    leave_tray(cx);
    cx.quit();
}

fn leave_tray(cx: &mut App) {
    let shell = cx.global_mut::<Shell>();
    shell.is_quitting = true;
    shell.tray.show(None);
}

fn keep_tray(cx: &mut App) {
    if tray_look(cx) != cx.global::<Shell>().tray_look {
        show_tray(cx);
    }
}

fn keep_dock_number(cx: &mut App) {
    let shell = cx.global::<Shell>();
    let number = shell.desktop.read(cx).state().dock_number();
    if habits(cx).has_dock_number && number != shell.dock_number {
        cx.global_mut::<Shell>().dock_number = number;
        dock::show(number, cx);
    }
}

fn show_tray(cx: &mut App) {
    if cx.global::<Shell>().is_quitting {
        return;
    }
    let look = tray_look(cx);
    let shell = cx.global_mut::<Shell>();
    shell.tray.show(look.as_ref());
    shell.tray_look = look;
}

pub fn has_tray(cx: &App) -> bool {
    tray_presence(cx) == TrayPresence::There
}

pub fn quits_when_closed(cx: &App) -> bool {
    habits(cx).lives_in_tray && tray_presence(cx) == TrayPresence::Missing
}

fn tray_presence(cx: &App) -> TrayPresence {
    cx.global::<Shell>().tray.presence()
}

fn follow_tray(cx: &mut App) {
    show_tray(cx);
    cx.refresh_windows();
    decide_without_window(cx);
}

fn wait_for_tray(cx: &mut App) {
    cx.global_mut::<Shell>().waits_for_tray = true;
    let waited = cx.background_executor().timer(TRAY_COMES_AFTER_LOGIN);
    cx.spawn(async move |cx| {
        waited.await;
        cx.update(|cx| {
            cx.global_mut::<Shell>().waits_for_tray = false;
            decide_without_window(cx);
        });
    })
    .detach();
}

fn decide_without_window(cx: &mut App) {
    let shell = cx.global::<Shell>();
    let has_window = shell.main.is_some() || shell.opens_main;
    if !habits(cx).lives_in_tray || shell.is_quitting || shell.waits_for_tray || has_window {
        return;
    }
    match tray_presence(cx) {
        TrayPresence::Unknown => {}
        TrayPresence::There => cx.global_mut::<Shell>().quits_without_tray = false,
        TrayPresence::Missing if cx.global::<Shell>().quits_without_tray => quit(cx),
        TrayPresence::Missing => open_main_window(cx),
    }
}

pub fn may_close_main(window: &mut Window, cx: &mut App) -> bool {
    let state = cx.global::<Shell>().desktop.read(cx).state();
    let words = Words(state.language);
    if state.knows_about_tray || !habits(cx).lives_in_tray || !has_tray(cx) {
        return true;
    }
    if std::mem::replace(&mut cx.global_mut::<Shell>().explains_closing, true) {
        apply_later(Action::LearnAboutTray, cx);
        return true;
    }
    window.activate_window();
    closing::explain(words, window, cx);
    false
}

pub fn close_main(window: &mut Window, cx: &mut App) {
    if may_close_main(window, cx) {
        window.remove_window();
    }
}

pub fn close_in_front(cx: &mut App) {
    let Some(front) = cx.active_window() else {
        return;
    };
    let is_main = cx.global::<Shell>().main == Some(front);
    front
        .update(cx, |_, window, cx| {
            if is_main {
                close_main(window, cx);
            } else {
                window.remove_window();
            }
        })
        .ok();
}

fn tray_look(cx: &App) -> Option<TrayLook> {
    let state = cx.global::<Shell>().desktop.read(cx).state();
    tray::look(system::running(cx), state)
}

fn notify(shown: &State, state: &State, notifier: &dyn Notifier) {
    if state.notifies && !shown.notifies {
        notifier.ask_permission();
    }
    let is_new = |told: &&Notification| !shown.notifications().contains(told);
    for told in state.notifications().iter().filter(is_new) {
        notifier.show(told);
    }
    for gone in shown.notifications() {
        if state
            .notifications()
            .iter()
            .all(|told| told.tag != gone.tag)
        {
            notifier.withdraw(&gone.tag);
        }
    }
}

pub fn look_up_system_choices(cx: &App) {
    let shell = cx.global::<Shell>();
    shell.notifier.look_up_permission();
    shell.notifier.look_up_sound();
    shell.login_item.look_up();
}

pub fn look_up_shown_system_choices(cx: &App) {
    let shell = cx.global::<Shell>();
    let settings = shell.settings;
    if settings.is_some_and(|settings| cx.windows().contains(&settings)) {
        look_up_system_choices(cx);
    } else {
        shell.login_item.look_up();
    }
}

pub fn has_notification_settings(cx: &App) -> bool {
    cx.global::<Shell>().notifier.has_settings()
}

pub fn open_notification_settings(cx: &App) {
    cx.global::<Shell>().notifier.open_settings();
}

pub fn desktop(cx: &App) -> Entity<Desktop> {
    cx.global::<Shell>().desktop.clone()
}

pub fn apply(action: Action, cx: &mut App) {
    let desktop = cx.global::<Shell>().desktop.clone();
    desktop.update(cx, |desktop, cx| {
        desktop.apply(action);
        cx.notify();
    });
}

pub fn apply_later(action: Action, cx: &mut App) {
    cx.defer(|cx| apply(action, cx));
}

pub fn open_to_write(action: Action, cx: &mut App) {
    cx.defer(|cx| {
        apply(action, cx);
        in_main(cx, |window, cx| {
            if let Some(shown) = conversation_in_view(window, cx) {
                shown.update(cx, |shown, cx| shown.focus(window, cx));
            }
        });
    });
}

fn show_choices(state: &State, cx: &mut App) {
    set_locale(match state.language {
        Language::English => "en",
        Language::TraditionalChinese => "zh-TW",
    });
    theme::apply(state.appearance, cx);
    show_menus(cx);
}

pub fn show_menus(cx: &mut App) {
    cx.defer(|cx| {
        let shell = cx.global::<Shell>();
        let main = shell.main;
        let state = shell.desktop.read(cx).state();
        let (language, chats) = (state.language, Chats::of(state));
        let not_in_git = commands::not_in_git(state);
        let workspace = commands::workspace_in_front(state);
        let arrangement = Arrangement::of(state);
        let (view, can_copy) = (shell.view_of_main, shell.can_copy);
        let is_checking_version = state.version_check == VersionCheck::Checking;
        let window = cx
            .active_window()
            .filter(|window| cx.windows().contains(window));
        let in_front = match window {
            Some(window) if main == Some(window) => InFront::Main,
            Some(_) => InFront::Settings,
            None => InFront::Nothing,
        };
        let now = Now {
            system: system::running(cx),
            chats,
            not_in_git,
            workspace,
            arrangement,
            view,
            is_checking_version,
            in_front,
            can_copy: can_copy && window.is_some(),
        };
        commands::show_menu_bar(language, &now, cx);
    });
}

pub fn main_looks_like(view: View, cx: &mut App) {
    if std::mem::replace(&mut cx.global_mut::<Shell>().view_of_main, view) != view {
        show_menus(cx);
    }
}

pub fn show_what_can_be_copied(terminal: Option<bool>, window: &mut Window, cx: &mut App) {
    if !window.is_window_active() {
        return;
    }
    let can_copy = terminal.unwrap_or_else(|| {
        has_selected_input(window, cx) || TextSelection::has_selection(window, cx)
    });
    if std::mem::replace(&mut cx.global_mut::<Shell>().can_copy, can_copy) != can_copy {
        show_menus(cx);
    }
}

fn has_selected_input(window: &mut Window, cx: &mut App) -> bool {
    match window.focused_input(cx) {
        Some(AnyInputState::Input(input)) => !input.read(cx).selected_range().is_empty(),
        Some(AnyInputState::Textarea(input)) => !input.read(cx).selected_range().is_empty(),
        _ => false,
    }
}

fn listen(cx: &mut App) {
    keys::bind_keys(cx);
    commands::listen(cx);
    cx.on_action(|Arrange(action): &Arrange, cx| apply_later(action.clone(), cx));
    cx.on_action(|_: &OpenHosts, cx| cx.defer(open_hosts));
    cx.on_action(|_: &PageUp, cx| in_conversation(cx, |view, cx| view.turn_page(-1., cx)));
    cx.on_action(|_: &PageDown, cx| in_conversation(cx, |view, cx| view.turn_page(1., cx)));
    cx.on_action(|_: &LatestMessage, cx| in_conversation(cx, ConversationView::go_to_latest));
    cx.on_window_closed(|cx, closed| {
        show_menus(cx);
        let main = cx.global::<Shell>().main;
        if main.is_some_and(|main| main.window_id() == closed) {
            let shell = cx.global_mut::<Shell>();
            shell.main = None;
            shell.explains_closing = false;
            keep_places(cx);
            apply(Action::SeeTerminal(false), cx);
            look_at_main(None, cx);
            cx.global_mut::<Shell>().quits_without_tray = true;
            decide_without_window(cx);
        }
    })
    .detach();
    cx.on_app_quit(|cx| {
        leave_tray(cx);
        let (withdrawn, notifications_gone) = Withdrawn::new();
        cx.global::<Shell>().notifier.withdraw_all(withdrawn);
        keep_places(cx);
        let desktop = cx.global::<Shell>().desktop.clone();
        let in_terminal = desktop.read(cx).state().terminal().is_some();
        apply(Action::SeeTerminal(false), cx);
        apply(Action::LookAtMainWindow(None), cx);
        let withdrawing = desktop.update(cx, |desktop, _| desktop.withdraw());
        let _ = cx
            .foreground_executor()
            .block_with_timeout(WITHDRAWING, withdrawing);
        let _ = cx
            .foreground_executor()
            .block_with_timeout(CLEARING_NOTIFICATIONS, notifications_gone);
        let timer = in_terminal.then(|| cx.background_executor().timer(LETTING_GO));
        async move {
            if let Some(timer) = timer {
                timer.await;
            }
        }
    })
    .detach();
}

pub fn listen_for_opening(mut opened_again: OpenedAgain, cx: &mut App) {
    cx.spawn(async move |cx| {
        while opened_again.next().await.is_some() {
            cx.update(come_forward);
        }
    })
    .detach();
}

fn come_forward(cx: &mut App) {
    reopen(cx);
    cx.activate(true);
}

pub fn reopen(cx: &mut App) {
    match cx.global::<Shell>().main {
        Some(main) => {
            main.update(cx, |_, window, _| window.activate_window())
                .ok();
        }
        None => open_main_window(cx),
    }
}

pub fn moved(window: &Window, cx: &mut App) {
    if let Some(placement) = placement::current(window, cx) {
        cx.global_mut::<Shell>().moved = Some(placement);
    }
}

pub fn looked_at(window: &Window, cx: &mut App) {
    let width = window.viewport_size().width.as_f32();
    let columns = Columns::for_width(width);
    look_at_main(window.is_window_active().then_some(columns), cx);
}

fn look_at_main(columns: Option<Columns>, cx: &mut App) {
    if std::mem::replace(&mut cx.global_mut::<Shell>().looked_at, columns) != columns {
        apply_later(Action::LookAtMainWindow(columns), cx);
    }
}

pub fn left_at(chat: ChatKey, place: Option<Place>, cx: &mut App) {
    cx.global_mut::<Shell>().left_at = Some((chat, place));
}

pub fn system_appearance_changed(cx: &mut App) {
    let desktop = cx.global::<Shell>().desktop.clone();
    theme::refresh(desktop.read(cx).state().appearance, cx);
}

fn keep_places(cx: &mut App) {
    if let Some((chat, place)) = cx.global_mut::<Shell>().left_at.take() {
        apply(Action::LeaveAt(chat, place), cx);
    }
    if let Some(placement) = cx.global_mut::<Shell>().moved.take() {
        apply(Action::PlaceWindow(placement), cx);
    }
    let desktop = cx.global::<Shell>().desktop.clone();
    desktop.update(cx, |desktop, _| desktop.finish_saving());
}

pub fn main_in_front(cx: &mut App, action: impl FnOnce(&mut Window) + 'static) {
    in_main(cx, |window, _| action(window));
}

pub fn in_main(cx: &mut App, action: impl FnOnce(&mut Window, &mut App) + 'static) {
    cx.defer(|cx| {
        let main = cx.global::<Shell>().main;
        if let Some(window) = main.filter(|main| cx.active_window() == Some(*main)) {
            window.update(cx, |_, window, cx| action(window, cx)).ok();
        }
    });
}

fn in_conversation(
    cx: &mut App,
    action: impl FnOnce(&mut ConversationView, &mut Context<ConversationView>) + 'static,
) {
    in_main(cx, |window, cx| {
        if let Some(conversation) = conversation_in_view(window, cx) {
            conversation.update(cx, action);
        }
    });
}

fn conversation_in_view(window: &Window, cx: &App) -> Option<Entity<ConversationView>> {
    let main = cx.global::<Shell>().view.as_ref()?.upgrade()?;
    main.read(cx).conversation_in_view(window, cx)
}

pub fn step_chat(step: Step, cx: &mut App) {
    in_main(cx, move |_, cx| apply(Action::StepChat(step), cx));
}

pub fn open_next_needing_you(cx: &mut App) {
    open_to_write(Action::OpenNextNeedingYou, cx);
}

pub fn toggle_pin(cx: &mut App) {
    on_selected_chat(Action::TogglePin, cx);
}

pub fn toggle_mute(cx: &mut App) {
    on_selected_chat(Action::ToggleMute, cx);
}

pub fn mark_unread(cx: &mut App) {
    on_selected_chat(Action::MarkUnread, cx);
}

pub fn rename_tab(cx: &mut App) {
    on_selected_chat(Action::RenameTab, cx);
}

pub fn close_tab(cx: &mut App) {
    on_selected_chat(Action::CloseTab, cx);
}

pub fn new_worktree(cx: &mut App) {
    on_tab_in_front(Action::NewWorktree, cx);
}

pub fn rename_workspace(cx: &mut App) {
    on_tab_in_front(Action::RenameWorkspace, cx);
}

pub fn close_workspace(cx: &mut App) {
    on_tab_in_front(Action::CloseWorkspace, cx);
}

fn on_tab_in_front(action: fn(ChatKey) -> Action, cx: &mut App) {
    let desktop = cx.global::<Shell>().desktop.clone();
    let tab = desktop.read(cx).state().tab_in_front().cloned();
    if let Some(tab) = tab {
        apply(action(tab), cx);
    }
}

pub fn show_layout(cx: &mut App) {
    let desktop = cx.global::<Shell>().desktop.clone();
    if matches!(desktop.read(cx).state().content(), Content::Terminal(_)) {
        apply(Action::ShowLayoutOfTerminal, cx);
    } else {
        on_selected_chat(Action::ShowLayout, cx);
    }
}

fn on_selected_chat(action: fn(ChatKey) -> Action, cx: &mut App) {
    let desktop = cx.global::<Shell>().desktop.clone();
    let selected = desktop.read(cx).state().selected_chat();
    if let Some(chat) = selected.map(|chat| chat.key.clone()) {
        apply(action(chat), cx);
    }
}

pub fn toggle_terminal(cx: &mut App) {
    let desktop = cx.global::<Shell>().desktop.clone();
    let action = match desktop.read(cx).state().terminal() {
        Some(_) => Action::ShowConversation,
        None => Action::ShowTerminal,
    };
    apply(action, cx);
}

pub fn terminal_view(cx: &App) -> Option<Entity<TerminalView>> {
    let main = cx.global::<Shell>().view.as_ref()?.upgrade()?;
    Some(main.read(cx).terminal())
}

pub fn request_input(cx: &App) -> Option<Entity<InputState>> {
    let main = cx.global::<Shell>().view.as_ref()?.upgrade()?;
    main.read(cx).request_input(cx)
}

pub fn composer_input(cx: &App) -> Option<Entity<TextareaState>> {
    let main = cx.global::<Shell>().view.as_ref()?.upgrade()?;
    Some(main.read(cx).composer_input(cx))
}

pub fn search_chats(cx: &mut App) {
    let columns = main_columns(cx).unwrap_or(Columns::Two);
    apply(Action::ShowSidebar(columns), cx);
    let shell = cx.global::<Shell>();
    let Some((main, view)) = shell.main.zip(shell.view.clone()) else {
        cx.global_mut::<Shell>().searches = true;
        return open_main_window(cx);
    };
    main.update(cx, |_, window, cx| {
        window.activate_window();
        view.update(cx, |view, cx| view.focus_search(window, cx))
            .ok();
    })
    .ok();
}

fn main_columns(cx: &mut App) -> Option<Columns> {
    let main = cx.global::<Shell>().main?;
    let width = main.update(cx, |_, window, _| window.viewport_size().width.as_f32());
    width.ok().map(Columns::for_width)
}

fn open_main_window(cx: &mut App) {
    if std::mem::replace(&mut cx.global_mut::<Shell>().opens_main, true) {
        return;
    }
    let desktop = cx.global::<Shell>().desktop.clone();
    let (width, height) = WindowPlacement::MINIMUM_SIZE;
    let (bounds, display) = placement::opening(desktop.read(cx).state().window.as_ref(), cx);
    let options = WindowOptions {
        window_bounds: Some(bounds),
        display_id: display,
        window_min_size: Some(size(px(width), px(height))),
        ..window_options()
    };
    let opened = cx.open_window(options, move |window, cx| {
        window.set_window_title("Purrdr");
        let view = cx.new(|cx| MainWindow::new(desktop, window, cx));
        let shell = cx.global_mut::<Shell>();
        shell.view = Some(view.downgrade());
        if std::mem::take(&mut shell.searches) {
            view.update(cx, |view, cx| view.focus_search(window, cx));
        }
        cx.new(|cx| Root::new(view, window, cx))
    });
    cx.spawn(async move |cx| match opened.await {
        Ok(window) => cx.update(|cx| {
            let shell = cx.global_mut::<Shell>();
            shell.main = Some(window.into());
            shell.opens_main = false;
            let opens_settings = std::mem::take(&mut shell.then_opens_settings);
            show_menus(cx);
            if opens_settings {
                open_settings(cx);
            }
        }),
        Err(error) => {
            eprintln!("Purrdr 開不了視窗:{error}");
            let language = cx.update(|cx| {
                let desktop = cx.global::<Shell>().desktop.clone();
                desktop.read(cx).state().language
            });
            system_message::show(Text::CannotOpenWindow, language);
            cx.update(quit);
        }
    })
    .detach();
}

pub fn open_about(cx: &mut App) {
    apply(Action::ShowSettingsPage(SettingsPage::About), cx);
    open_settings(cx);
}

fn open_hosts(cx: &mut App) {
    apply(Action::ShowSettingsPage(SettingsPage::Hosts), cx);
    open_settings(cx);
}

pub fn add_connection(host: HostId, cx: &mut App) {
    cx.defer(|cx| {
        apply(Action::AddConnectionTo(host), cx);
        reopen(cx);
    });
}

pub fn reload_shown_host(cx: &mut App) {
    let state = cx.global::<Shell>().desktop.read(cx).state();
    if let Some(host) = state.host_page.clone() {
        apply_later(Action::ReloadHost(host), cx);
    }
}

pub fn leave_guide(action: Action, cx: &mut App) {
    cx.defer(|cx| {
        let desktop = cx.global::<Shell>().desktop.clone();
        let state = desktop.read(cx).state();
        let to = state.adding_connection_to.clone();
        let host = match &state.adding_host {
            Some(AddingHost::MethodAdded(host) | AddingHost::AlreadyHere(host)) => {
                to.map(|_| host.clone())
            }
            _ => to,
        };
        apply(action, cx);
        if let Some(host) = host {
            apply(Action::ShowHostPage(host), cx);
            open_settings(cx);
        }
    });
}

pub fn new_chat(cx: &mut App) {
    apply(Action::NewChat, cx);
    reopen(cx);
}

pub fn add_host(cx: &mut App) {
    apply(Action::AddHost, cx);
    reopen(cx);
}

pub fn check_for_updates(cx: &mut App) {
    apply(Action::CheckForNewVersion, cx);
    reopen(cx);
}

pub fn open_settings(cx: &mut App) {
    if let Some(settings) = cx.global::<Shell>().settings {
        let shown = settings.update(cx, |_, window, _| window.activate_window());
        if shown.is_ok() {
            return;
        }
    }
    let desktop = cx.global::<Shell>().desktop.clone();
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, layout::SETTINGS_WINDOW, cx)),
        window_min_size: Some(layout::SETTINGS_WINDOW),
        is_minimizable: false,
        is_resizable: false,
        ..window_options()
    };
    cx.open_window(options, move |window, cx| {
        cx.global_mut::<Shell>().settings = Some(window.window_handle());
        let view = cx.new(|cx| SettingsWindow::new(desktop, window, cx));
        cx.new(|cx| Root::new(view, window, cx))
    })
    .detach_and_log_err(cx);
}

pub fn toggle_sidebar(cx: &mut App) {
    if let Some(columns) = main_columns(cx) {
        apply(Action::ToggleSidebar(columns), cx);
    }
}
