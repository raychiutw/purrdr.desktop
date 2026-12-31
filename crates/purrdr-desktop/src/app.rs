use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::{Root, TextSelection};
use gpui_kit::component::input::{AnyInputState, InputState, TextareaState};
use gpui_kit::component::{WindowExt as _, set_locale};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyWindowHandle, App, ClipboardItem, Context, Entity, Global, PathPromptOptions, QuitMode,
    WeakEntity, Window, WindowBounds, WindowId, WindowOptions, px, size,
};
use purrdr_desktop_core::{
    Action, AddingHost, AskedTo, ChatKey, Columns, Content, Desktop, EditorAct, FilesAct, HostId,
    HostPart, Language, LoginItemStatus, NewDeviceKey, Notification, NotificationTag, OpenedAgain,
    Place, ReadyFile, SettingsPage, State, Step, TabAct, Text, TextChange, ToAttach, Typed,
    UpkeepAct, VersionCheck, ViewAct, Viewer, WindowPlacement,
};

use crate::about::AboutWindow;
use crate::arrangement::Arrangement;
use crate::chat_window::ChatWindowView;
use crate::commands::{
    self, AgentsToStop, Arrange, AskToStop, Chats, InFront, NewOf, Now, OpenFirstFiles,
    OpenHostPage, OpenHosts, OpenWindow, ShowWindow, ShowWork, View, Work,
};
use crate::conversation_view::ConversationView;
use crate::keys::{self, LatestMessage, PageDown, PageUp};
use crate::login_item::{self, LoginItem, LoginItemAnswer, LoginItemNews};
use crate::main_window::MainWindow;
use crate::notifier::{Clicks, Notifier, Permission, Permissions, Sounds, Withdrawn};
use crate::opened_link::LinkNotices;
use crate::parts::{Words, window_options};
use crate::settings_window::{self, SettingsWindow};
use crate::system::{self, System, habits};
use crate::system_panels::Question;
use crate::tailscale_view::TailscaleView;
use crate::terminal_view::TerminalView;
use crate::tray::{self, Tray, TrayChoice, TrayEvent, TrayEvents, TrayLook, TrayPresence};
use crate::work_windows::{self, WorkWindow};
use crate::{
    agents_view, closing, diagnostic_view, dock, file_card, layout, placement, quit_requests,
    setup_code, system_files, system_message, theme, web_pages,
};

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
    then_exports_log: bool,
    then_asks_to_quit: bool,
    then_tells_address: Option<&'static str>,
    looked_at: Option<Columns>,
    view: Option<WeakEntity<MainWindow>>,
    settings: Option<AnyWindowHandle>,
    about: Option<AnyWindowHandle>,
    chats: HashMap<ChatKey, ShownChat>,
    brings_chats_back: bool,
    chat_in_front: Option<ChatKey>,
    asks_in: Viewer,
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
    asks_to_quit_in: Option<AnyWindowHandle>,
    tailscale: Entity<TailscaleView>,
    link_notices: Entity<LinkNotices>,
}

impl Global for Shell {}

#[derive(Default)]
struct ShownChat {
    window: Option<AnyWindowHandle>,
    view: Option<WeakEntity<ChatWindowView>>,
    is_full_screen: bool,
    moved: Option<WindowPlacement>,
}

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
    let tailscale = cx.new(|cx| TailscaleView::new(desktop.clone(), cx));
    let link_notices = cx.new(|cx| LinkNotices::new(desktop.clone(), cx));
    cx.set_global(Shell {
        desktop: desktop.clone(),
        notifier: notifier.clone(),
        login_item: login_item.clone(),
        unanswered_turns: 0,
        main: None,
        opens_main: false,
        then_opens_settings: false,
        then_exports_log: false,
        then_asks_to_quit: false,
        then_tells_address: None,
        looked_at: None,
        view: None,
        settings: None,
        about: None,
        chats: HashMap::new(),
        brings_chats_back: true,
        chat_in_front: None,
        asks_in: Viewer::Main,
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
        asks_to_quit_in: None,
        tailscale,
        link_notices,
    });
    work_windows::start(cx);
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
        let front = (in_front(cx), work_windows::in_front(cx));
        if (state.language, state.appearance) != (shown.language, shown.appearance) {
            show_choices(&state, cx);
        } else if menus_need(&front, &state) != menus_need(&front, &shown) {
            show_menus(cx);
        }
        if !cx.global::<Shell>().is_quitting {
            notify(&shown, &state, &*notifier);
        }
        shown = state;
        take_files(&desktop, cx);
        keep_tray(cx);
        keep_dock_number(cx);
        keep_asking_first(cx);
        cx.defer(work_windows::keep_up);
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

fn take_files(desktop: &Entity<Desktop>, cx: &mut App) {
    for file in desktop.update(cx, |desktop, _| desktop.take_ready_files()) {
        if let Some(text) = file.copied() {
            cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
        }
        match file {
            ReadyFile::Open(file) => system_files::open(&file, cx),
            ReadyFile::QuickLook(file) => system_files::quick_look(&file, cx),
            ReadyFile::HoldsPage(file, wanted) => cx.defer(move |cx| {
                if let Some(window) = window_to_ask_in(cx) {
                    let ask = |_, window: &mut Window, cx: &mut App| {
                        file_card::ask_then(&file, wanted, window, cx);
                    };
                    window.update(cx, ask).ok();
                }
            }),
            ReadyFile::Copy(_) => {}
        }
    }
}

fn menus_need(
    (front, work): &(Option<Viewer>, Option<WorkWindow>),
    state: &State,
) -> impl PartialEq + use<> {
    let (front, work) = (front.as_ref(), work.as_ref());
    let viewer = front.unwrap_or(&Viewer::Main);
    (
        Chats::seen_by(viewer, state),
        Arrangement::of(state),
        commands::workspace_seen_by(viewer, state),
        OpenWindow::all(state, front),
        what_reloads(front, work, state).is_some(),
        state.version_check,
        Work::of(state, front, work),
        AgentsToStop::seen_by(viewer, state),
    )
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
    let state = shell.desktop.read(cx).state();
    let opens_settings = state.opens_settings(&tag);
    let beside = state.window_told_of(&tag).map(|window| window.chat.clone());
    apply(Action::OpenNotification(tag), cx);
    if let Some(chat) = beside {
        show_chat_window(&chat, cx);
        cx.activate(true);
    } else {
        come_forward_to(opens_settings, cx);
    }
}

pub fn open_link(link: Typed, cx: &mut App) {
    let state = cx.global::<Shell>().desktop.read(cx).state();
    let is_about_host = state.linked_host(&link).is_some();
    apply(Action::OpenLink(link), cx);
    come_forward_to(is_about_host, cx);
}

fn come_forward_to(settings: bool, cx: &mut App) {
    if settings && cx.global::<Shell>().main.is_some() {
        open_settings(cx);
        cx.activate(true);
    } else {
        cx.global_mut::<Shell>().then_opens_settings = settings;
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

pub fn is_quitting(cx: &App) -> bool {
    cx.global::<Shell>().is_quitting
}

pub fn quit(cx: &mut App) {
    cx.defer(|cx| {
        let shell = cx.global::<Shell>();
        if shell.asks_to_quit_in.is_some() {
            return;
        }
        let state = shell.desktop.read(cx).state();
        let losses = LostByQuitting::of(state);
        if losses.is_nothing() {
            return quit_now(cx);
        }
        let window = window_to_ask_in(cx);
        let Some(window) = window.or_else(|| cx.windows().first().copied()) else {
            cx.global_mut::<Shell>().then_asks_to_quit = true;
            return open_main_window(cx);
        };
        cx.global_mut::<Shell>().asks_to_quit_in = Some(window);
        cx.activate(true);
        let asked = window.update(cx, |_, window, cx| {
            window.activate_window();
            losses.ask(window, cx);
        });
        if asked.is_err() {
            cx.global_mut::<Shell>().asks_to_quit_in = None;
        }
    });
}

#[derive(Clone, Copy)]
struct LostByQuitting {
    unsaved: usize,
    transfers: usize,
    may_leave_a_part: bool,
    unsent: usize,
}

impl LostByQuitting {
    fn of(state: &State) -> Self {
        Self {
            unsaved: state.unsaved_editors(),
            transfers: state.transfers_under_way,
            may_leave_a_part: state.folder_uploads_under_way > 0,
            unsent: match state.unsent.are_lost_by_quitting() {
                true => state.unsent.count,
                false => 0,
            },
        }
    }

    fn is_nothing(self) -> bool {
        self.unsaved == 0 && self.transfers == 0 && self.unsent == 0
    }

    fn ask(self, window: &mut Window, cx: &mut App) {
        if self.unsaved > 0 {
            self.ask_about_unsaved(window, cx);
        } else if self.transfers > 0 {
            self.ask_about_transfers(window, cx);
        } else if self.unsent > 0 {
            self.ask_about_unsent(window, cx);
        } else {
            cx.global_mut::<Shell>().asks_to_quit_in = None;
            cx.defer(quit_now);
        }
    }

    fn ask_about_unsaved(self, window: &mut Window, cx: &mut App) {
        let words = words(cx);
        Question::new(
            words.counted(Text::UnsavedChanges, self.unsaved),
            words.get(Text::UnsavedChangesTold),
            words.get(Text::QuitWithoutSaving),
        )
        .or(words.get(Text::ReviewChanges))
        .destructive()
        .ask_either(window, cx, move |quits, window, cx| {
            if quits {
                return Self { unsaved: 0, ..self }.ask(window, cx);
            }
            cx.global_mut::<Shell>().asks_to_quit_in = None;
            cx.defer(|cx| {
                let state = cx.global::<Shell>().desktop.read(cx).state();
                let mut editors = state.editors.iter();
                let unsaved = editors.find(|editor| editor.is_changed);
                if let Some(editor) = unsaved.map(|editor| editor.id) {
                    work_windows::show(&WorkWindow::Editor(editor), cx);
                }
            });
        });
    }

    fn ask_about_transfers(self, window: &mut Window, cx: &mut App) {
        let words = words(cx);
        let told = match self.may_leave_a_part {
            true => Text::QuittingLeavesAPart,
            false => Text::QuittingStopsTransfersTold,
        };
        let question = Question::new(
            words.get(Text::QuittingStopsTransfers),
            words.counted(told, self.transfers),
            words.get(Text::QuitAndStop),
        );
        let rest = Self {
            transfers: 0,
            ..self
        };
        rest.ask_after(question, window, cx);
    }

    fn ask_about_unsent(self, window: &mut Window, cx: &mut App) {
        let state = cx.global::<Shell>().desktop.read(cx).state();
        let words = Words(state.language);
        let title = match self.unsent {
            1 => words.get(Text::OneUnsentMessage).to_owned(),
            count => words.counted(Text::SomeUnsentMessages, count),
        };
        let told = match state.offline_content.is_on {
            true => words.get(Text::UnsentCannotBeSaved),
            false => words.get(Text::UnsentAreLost),
        };
        let question = Question::new(title, told, words.get(Text::Quit));
        Self { unsent: 0, ..self }.ask_after(question, window, cx);
    }

    fn ask_after(self, question: Question, window: &mut Window, cx: &mut App) {
        question
            .or(words(cx).get(Text::Cancel))
            .destructive()
            .ask_either(window, cx, move |quits, window, cx| {
                if quits {
                    return self.ask(window, cx);
                }
                cx.global_mut::<Shell>().asks_to_quit_in = None;
            });
    }
}

fn words(cx: &App) -> Words {
    Words(cx.global::<Shell>().desktop.read(cx).state().language)
}

pub fn would_lose_by_quitting(cx: &App) -> bool {
    let shell = cx.global::<Shell>();
    !shell.is_quitting && !LostByQuitting::of(shell.desktop.read(cx).state()).is_nothing()
}

fn keep_asking_first(cx: &App) {
    quit_requests::ask_first(would_lose_by_quitting(cx), cx);
}

pub fn quit_now(cx: &mut App) {
    leave_tray(cx);
    keep_asking_first(cx);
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
    let has_window = shell.main.is_some()
        || shell.opens_main
        || !shell.chats.is_empty()
        || work_windows::has_any(cx);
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
    let shell = cx.global::<Shell>();
    let is_main = shell.main == Some(front);
    let is_settings = shell.settings == Some(front);
    front
        .update(cx, |_, window, cx| {
            if is_main {
                close_main(window, cx);
            } else if !is_settings || settings_window::may_close(window, cx) {
                work_windows::close(window, cx);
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

pub fn open_from_list(chat: ChatKey, cx: &mut App) {
    let main = cx.global::<Shell>().view.as_ref();
    if let Some(main) = main.and_then(WeakEntity::upgrade) {
        main.update(cx, |main, _| main.is_pressed_on_list());
    }
    open_to_write(Action::OpenChat(chat), cx);
}

fn ask_what_waits(cx: &mut App) {
    let shell = cx.global::<Shell>();
    let (tailscale, link_notices) = (shell.tailscale.clone(), shell.link_notices.clone());
    tailscale.update(cx, |_, cx| TailscaleView::follow_later(cx));
    link_notices.update(cx, |_, cx| LinkNotices::follow_later(cx));
}

pub fn window_in_front(cx: &mut App) -> Option<AnyWindowHandle> {
    let active = |cx: &App| {
        let active = cx.active_window();
        active.filter(|active| cx.windows().contains(active))
    };
    if active(cx).is_none() {
        come_forward(cx);
    }
    active(cx).or_else(|| window_to_ask_in(cx))
}

pub fn tell_address_later(page: &'static str, cx: &mut App) {
    cx.global_mut::<Shell>().then_tells_address = Some(page);
}

pub fn window_to_ask_in(cx: &App) -> Option<AnyWindowHandle> {
    let shell = cx.global::<Shell>();
    let windows = cx.windows();
    let active = cx
        .active_window()
        .filter(|active| Some(*active) != shell.about);
    let mut choices = [active, shell.main, shell.settings, shell.about].into_iter();
    choices.find_map(|window| window.filter(|window| windows.contains(window)))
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
        let state = shell.desktop.read(cx).state();
        let front = in_front(cx);
        let work_front = work_windows::in_front(cx);
        let viewer = front.clone().unwrap_or_default();
        let (language, chats) = (state.language, Chats::seen_by(&viewer, state));
        let not_in_git = commands::not_in_git(&viewer, state);
        let workspace = commands::workspace_seen_by(&viewer, state);
        let arrangement = Arrangement::of(state);
        let agents = AgentsToStop::seen_by(&viewer, state);
        let is_full_screen = match &viewer {
            Viewer::Main => shell.view_of_main.is_full_screen,
            Viewer::Window(chat) => shell.chats.get(chat).is_some_and(|it| it.is_full_screen),
            Viewer::Shell(_) => false,
        };
        let is_full_screen = match &work_front {
            Some(which) => work_windows::is_full_screen(which, cx),
            None => is_full_screen,
        };
        let view = View {
            is_full_screen,
            ..shell.view_of_main
        };
        let (can_copy, can_reload) = (
            shell.can_copy,
            !is_about_in_front(cx)
                && what_reloads(front.as_ref(), work_front.as_ref(), state).is_some(),
        );
        let work = Work::of(state, front.as_ref(), work_front.as_ref());
        let windows = OpenWindow::all(state, front.as_ref());
        let is_checking_version = state.version_check == VersionCheck::Checking;
        let new_items = state.new_items().clone();
        let window = cx
            .active_window()
            .filter(|window| cx.windows().contains(window));
        let in_front = match (&front, window) {
            (Some(Viewer::Main), _) => InFront::Main,
            (Some(Viewer::Window(_) | Viewer::Shell(_)), _) => InFront::Chat,
            (None, Some(_)) => match work_front {
                Some(WorkWindow::Files(_)) => InFront::Files,
                Some(WorkWindow::Editor(_)) => InFront::Editor,
                Some(WorkWindow::Shell(_)) => InFront::Shell,
                None => InFront::Settings,
            },
            (None, None) => InFront::Nothing,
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
            windows,
            can_reload,
            can_copy: can_copy && window.is_some(),
            work,
            agents,
            new_items,
        };
        commands::show_menu_bar(language, &now, cx);
    });
}

pub fn main_looks_like(view: View, cx: &mut App) {
    if std::mem::replace(&mut cx.global_mut::<Shell>().view_of_main, view) != view {
        show_menus(cx);
    }
}

pub fn chat_looks_like(chat: &ChatKey, is_full_screen: bool, cx: &mut App) {
    let Some(shown) = cx.global_mut::<Shell>().chats.get_mut(chat) else {
        return;
    };
    if std::mem::replace(&mut shown.is_full_screen, is_full_screen) != is_full_screen {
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
    cx.on_action(|AskToStop(which): &AskToStop, cx| {
        let which = which.clone();
        on_front(cx, move |viewer, window, cx| {
            agents_view::ask_from_menu(viewer, which.as_ref(), window, cx);
        });
    });
    cx.on_action(|NewOf(item): &NewOf, cx| {
        let item = item.clone();
        cx.defer(move |cx| {
            apply(Action::New(item), cx);
            reopen(cx);
        });
    });
    cx.on_action(|page: &OpenHostPage, cx| match page.part.clone() {
        Some(part) => show_host_part(page.host.clone(), part, cx),
        None => show_host_page(page.host.clone(), cx),
    });
    cx.on_action(|ShowWindow(viewer): &ShowWindow, cx| {
        let viewer = viewer.clone();
        cx.defer(move |cx| show_window(&viewer, cx));
    });
    cx.on_action(|ShowWork(which): &ShowWork, cx| {
        let which = which.clone();
        cx.defer(move |cx| work_windows::show(&which, cx));
    });
    cx.on_action(|_: &OpenFirstFiles, cx| {
        cx.defer(|cx| {
            let state = cx.global::<Shell>().desktop.read(cx).state();
            let host = state.hosts.iter().find(|host| host.is_reached);
            if let Some(host) = host.map(|host| host.id.clone()) {
                apply(Action::OpenFiles(host), cx);
            }
        });
    });
    cx.on_action(|_: &OpenHosts, cx| cx.defer(open_hosts));
    cx.on_action(|_: &PageUp, cx| in_conversation(cx, |view, cx| view.turn_page(-1., cx)));
    cx.on_action(|_: &PageDown, cx| in_conversation(cx, |view, cx| view.turn_page(1., cx)));
    cx.on_action(|_: &LatestMessage, cx| in_conversation(cx, ConversationView::go_to_latest));
    cx.on_window_closed(|cx, closed| {
        show_menus(cx);
        ask_what_waits(cx);
        let shell = cx.global_mut::<Shell>();
        let is_closed = |window: &mut AnyWindowHandle| window.window_id() == closed;
        shell.asks_to_quit_in.take_if(is_closed);
        if shell.main.take_if(is_closed).is_some() {
            shell.explains_closing = false;
            keep_places(cx);
            act(&Viewer::Main, ViewAct::SeeTerminal(false), cx);
            look_at_main(None, cx);
        }
        chat_window_closed(closed, cx);
        work_windows::closed(closed, cx);
        cx.global_mut::<Shell>().quits_without_tray = true;
        decide_without_window(cx);
    })
    .detach();
    cx.on_app_quit(|cx| {
        leave_tray(cx);
        setup_code::clear(cx);
        let (withdrawn, notifications_gone) = Withdrawn::new();
        cx.global::<Shell>().notifier.withdraw_all(withdrawn);
        let desktop = cx.global::<Shell>().desktop.clone();
        desktop.read(cx).ends();
        let state = desktop.read(cx).state();
        let in_terminal = |viewer: &Viewer| {
            let view = state.view(viewer);
            view.is_some_and(|view| view.terminal.is_some())
        };
        let viewers: Vec<_> = state.viewers().into_iter().filter(in_terminal).collect();
        for viewer in &viewers {
            act(viewer, ViewAct::SeeTerminal(false), cx);
        }
        apply(Action::LookAtMainWindow(None), cx);
        apply(Action::LookAtChatWindow(None), cx);
        keep_places(cx);
        let withdrawing = desktop.update(cx, |desktop, _| desktop.withdraw());
        let _ = cx
            .foreground_executor()
            .block_with_timeout(WITHDRAWING, withdrawing);
        let _ = cx
            .foreground_executor()
            .block_with_timeout(CLEARING_NOTIFICATIONS, notifications_gone);
        let timer = (!viewers.is_empty()).then(|| cx.background_executor().timer(LETTING_GO));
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
        while let Some(asked) = opened_again.next().await {
            cx.update(|cx| match asked {
                AskedTo::ComeForward => come_forward(cx),
                AskedTo::Open(link) => open_link(link, cx),
            });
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
        act(&Viewer::Main, ViewAct::LeaveAt(chat, place), cx);
    }
    if let Some(placement) = cx.global_mut::<Shell>().moved.take() {
        apply(Action::PlaceWindow(placement), cx);
    }
    let chats = cx.global_mut::<Shell>().chats.iter_mut();
    let moved = chats.filter_map(|(chat, shown)| Some((chat.clone(), shown.moved.take()?)));
    let moved: Vec<_> = moved.collect();
    for (chat, placement) in moved {
        apply(Action::PlaceChatWindow(chat, placement), cx);
    }
    for place in work_windows::places_to_keep(cx) {
        apply(place, cx);
    }
    let desktop = cx.global::<Shell>().desktop.clone();
    desktop.update(cx, |desktop, _| desktop.finish_saving());
}

pub fn in_front(cx: &App) -> Option<Viewer> {
    let shell = cx.global::<Shell>();
    let front = cx.active_window()?;
    if shell.main == Some(front) {
        return Some(Viewer::Main);
    }
    let mut chats = shell.chats.iter();
    let (chat, _) = chats.find(|(_, shown)| shown.window == Some(front))?;
    Some(Viewer::Window(chat.clone()))
}

pub fn on_front(cx: &mut App, action: impl FnOnce(&Viewer, &mut Window, &mut App) + 'static) {
    cx.defer(|cx| {
        if let Some((viewer, window)) = in_front(cx).zip(cx.active_window()) {
            window
                .update(cx, |_, window, cx| action(&viewer, window, cx))
                .ok();
        }
    });
}

pub fn on_front_window(cx: &mut App, action: fn(&mut Window)) {
    cx.defer(move |cx| {
        let can_change = in_front(cx).is_some() || work_windows::in_front(cx).is_some();
        if let Some(window) = cx.active_window().filter(|_| can_change) {
            window.update(cx, |_, window, _| action(window)).ok();
        }
    });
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
    on_front(cx, |viewer, window, cx| {
        let shown = match viewer {
            Viewer::Main => conversation_in_view(window, cx),
            Viewer::Window(chat) => {
                chat_view(chat, cx).and_then(|view| view.read(cx).conversation_in_view(cx))
            }
            Viewer::Shell(_) => None,
        };
        if let Some(conversation) = shown {
            conversation.update(cx, action);
        }
    });
}

pub fn comment_on_line(cx: &mut App) {
    in_main(cx, |_, cx| {
        let main = cx.global::<Shell>().view.as_ref();
        if let Some(main) = main.and_then(WeakEntity::upgrade) {
            let diff = main.read(cx).diff();
            diff.update(cx, |diff, cx| diff.comment_here(cx));
        }
    });
}

fn conversation_in_view(window: &Window, cx: &App) -> Option<Entity<ConversationView>> {
    let main = cx.global::<Shell>().view.as_ref()?.upgrade()?;
    main.read(cx).conversation_in_view(window, cx)
}

fn in_front_when(
    can: fn(Chats) -> bool,
    cx: &mut App,
    act: impl FnOnce(&Viewer, &mut Window, &mut App) + 'static,
) {
    on_front(cx, move |viewer, window, cx| {
        if can(Chats::seen_by(viewer, desktop(cx).read(cx).state())) {
            act(viewer, window, cx);
        }
    });
}

pub fn find(cx: &mut App) {
    in_front_when(Chats::can_find, cx, |viewer, window, cx| {
        if let Some(view) = conversation_view(viewer, cx) {
            view.update(cx, |view, cx| view.find(window, cx));
        }
    });
}

pub fn step_hit(step: Step, cx: &mut App) {
    in_front_when(Chats::can_find, cx, move |viewer, _, cx| {
        let step = match step {
            Step::Next => ViewAct::FindNext,
            Step::Previous => ViewAct::FindPrevious,
        };
        act(viewer, step, cx);
    });
}

pub fn resize_text(change: TextChange, cx: &mut App) {
    in_front_when(Chats::in_conversation, cx, move |_, _, cx| {
        apply(Action::ResizeText(change), cx)
    });
}

pub fn leave_finding(viewer: &Viewer, window: &mut Window, cx: &mut App) {
    act_later(viewer, ViewAct::LeaveFinding, cx);
    if let Some(view) = conversation_view(viewer, cx) {
        let view = view.clone();
        window.defer(cx, move |window, cx| {
            view.update(cx, |view, cx| view.focus(window, cx));
        });
    }
}

pub fn step_chat(step: Step, cx: &mut App) {
    in_main(cx, move |_, cx| apply(Action::StepChat(step), cx));
}

pub fn open_next_needing_you(cx: &mut App) {
    open_to_write(Action::OpenNextNeedingYou, cx);
}

pub fn toggle_pin(viewer: &Viewer, cx: &mut App) {
    on_chat_in(viewer, Action::TogglePin, cx);
}

pub fn toggle_mute(viewer: &Viewer, cx: &mut App) {
    on_chat_in(viewer, Action::ToggleMute, cx);
}

pub fn mark_unread(viewer: &Viewer, cx: &mut App) {
    on_chat_in(viewer, Action::MarkUnread, cx);
}

pub fn rename_tab(viewer: &Viewer, cx: &mut App) {
    ask_in(viewer, cx);
    on_chat_in(viewer, Action::RenameTab, cx);
}

pub fn close_tab(viewer: &Viewer, cx: &mut App) {
    ask_in(viewer, cx);
    on_chat_in(viewer, Action::CloseTab, cx);
}

pub fn new_worktree(viewer: &Viewer, cx: &mut App) {
    on_tab_seen_by(viewer, Action::NewWorktree, cx);
    move_to_main_from(viewer, cx);
}

pub fn rename_workspace(viewer: &Viewer, cx: &mut App) {
    ask_in(viewer, cx);
    on_tab_seen_by(viewer, Action::RenameWorkspace, cx);
}

pub fn close_workspace(viewer: &Viewer, cx: &mut App) {
    ask_in(viewer, cx);
    on_tab_seen_by(viewer, Action::CloseWorkspace, cx);
}

pub fn asks_in(viewer: &Viewer, cx: &App) -> bool {
    cx.global::<Shell>().asks_in == *viewer
}

pub fn change_from_list(action: Action, cx: &mut App) {
    ask_in(&Viewer::Main, cx);
    apply_later(action, cx);
}

fn ask_in(viewer: &Viewer, cx: &mut App) {
    let shell = cx.global::<Shell>();
    if !shell.desktop.read(cx).state().is_changing_tab() {
        cx.global_mut::<Shell>().asks_in = viewer.clone();
    }
}

pub fn attach_files(viewer: &Viewer, cx: &mut App) {
    let state = cx.global::<Shell>().desktop.read(cx).state();
    let chat = state.chat_in(viewer).map(|chat| chat.key.clone());
    let can_attach = state
        .view(viewer)
        .is_some_and(|view| view.composer.can_attach() && view.terminal.is_none());
    let Some(chat) = chat.filter(|_| can_attach) else {
        return;
    };
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: true,
        prompt: None,
    });
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(paths))) = chosen.await {
            cx.update(|cx| apply(Action::Attach(chat, ToAttach::Files(paths)), cx));
        }
    })
    .detach();
}

pub fn open_terminal_tab(viewer: &Viewer, tab: ChatKey, cx: &mut App) {
    apply_later(Action::OpenTerminalTab(tab), cx);
    move_to_main_from(viewer, cx);
}

pub fn show_host_page(host: HostId, cx: &mut App) {
    cx.defer(|cx| {
        apply(Action::ShowHostPage(host), cx);
        open_settings(cx);
    });
}

pub fn show_host_service(host: HostId, cx: &mut App) {
    show_host_part(host, HostPart::HostService, cx);
}

pub fn show_agent_integration(host: HostId, cx: &mut App) {
    show_host_part(host, HostPart::Agents, cx);
}

pub fn show_host_part(host: HostId, part: HostPart, cx: &mut App) {
    cx.defer(move |cx| {
        apply(Action::ShowHostPage(host.clone()), cx);
        let show = UpkeepAct::Show(part);
        apply(Action::OnHost(host, show), cx);
        open_settings(cx);
    });
}

fn move_to_main_from(viewer: &Viewer, cx: &mut App) {
    if *viewer != Viewer::Main {
        cx.defer(reopen);
    }
}

fn on_tab_seen_by(viewer: &Viewer, action: fn(ChatKey) -> Action, cx: &mut App) {
    let desktop = cx.global::<Shell>().desktop.clone();
    let tab = commands::tab_seen_by(viewer, desktop.read(cx).state()).cloned();
    if let Some(tab) = tab {
        apply(action(tab), cx);
    }
}

pub fn show_layout(viewer: &Viewer, cx: &mut App) {
    let desktop = cx.global::<Shell>().desktop.clone();
    let shows_terminal = matches!(desktop.read(cx).state().content(), Content::Terminal(_));
    if *viewer == Viewer::Main && shows_terminal {
        apply(Action::ShowLayoutOfTerminal, cx);
    } else {
        on_chat_in(viewer, Action::ShowLayout, cx);
        move_to_main_from(viewer, cx);
    }
}

fn on_chat_in(viewer: &Viewer, action: fn(ChatKey) -> Action, cx: &mut App) {
    let desktop = cx.global::<Shell>().desktop.clone();
    let chat = desktop.read(cx).state().chat_in(viewer);
    if let Some(chat) = chat.map(|chat| chat.key.clone()) {
        apply(action(chat), cx);
    }
}

pub fn toggle_terminal(viewer: &Viewer, cx: &mut App) {
    let desktop = cx.global::<Shell>().desktop.clone();
    let Some(view) = desktop.read(cx).state().view(viewer) else {
        return;
    };
    let toggled = match view.terminal {
        Some(_) => ViewAct::ShowConversation,
        None => ViewAct::ShowTerminal,
    };
    act(viewer, toggled, cx);
}

pub fn act(viewer: &Viewer, act: ViewAct, cx: &mut App) {
    apply(Action::InView(viewer.clone(), act), cx);
}

pub fn act_later(viewer: &Viewer, act: ViewAct, cx: &mut App) {
    apply_later(Action::InView(viewer.clone(), act), cx);
}

pub fn terminal_view(viewer: &Viewer, cx: &App) -> Option<Entity<TerminalView>> {
    match viewer {
        Viewer::Main => {
            let main = cx.global::<Shell>().view.as_ref()?.upgrade()?;
            Some(main.read(cx).terminal())
        }
        Viewer::Window(chat) => Some(chat_view(chat, cx)?.read(cx).terminal()),
        Viewer::Shell(shell) => work_windows::terminal_of(shell, cx),
    }
}

fn conversation_view(viewer: &Viewer, cx: &App) -> Option<Entity<ConversationView>> {
    match viewer {
        Viewer::Main => {
            let main = cx.global::<Shell>().view.as_ref()?.upgrade()?;
            Some(main.read(cx).conversation())
        }
        Viewer::Window(chat) => Some(chat_view(chat, cx)?.read(cx).conversation()),
        Viewer::Shell(_) => None,
    }
}

pub fn request_input(viewer: &Viewer, cx: &App) -> Option<Entity<InputState>> {
    let shown = conversation_view(viewer, cx)?;
    shown.read(cx).request()?.read(cx).input()
}

pub fn composer_input(viewer: &Viewer, cx: &App) -> Option<Entity<TextareaState>> {
    conversation_view(viewer, cx)?.read(cx).composer_input(cx)
}

pub fn find_input(viewer: &Viewer, cx: &App) -> Option<Entity<InputState>> {
    conversation_view(viewer, cx)?.read(cx).find_input()
}

fn chat_view(chat: &ChatKey, cx: &App) -> Option<Entity<ChatWindowView>> {
    let shown = cx.global::<Shell>().chats.get(chat)?;
    shown.view.as_ref()?.upgrade()
}

fn show_window(viewer: &Viewer, cx: &mut App) {
    match viewer {
        Viewer::Main => reopen(cx),
        Viewer::Window(chat) => show_chat_window(chat, cx),
        Viewer::Shell(shell) => work_windows::show(&WorkWindow::Shell(shell.clone()), cx),
    }
}

pub fn bring_all_to_front(cx: &mut App) {
    cx.activate(true);
    let windows = cx.window_stack().unwrap_or_else(|| cx.windows());
    let in_front = cx.active_window();
    for window in windows.into_iter().rev().chain(in_front) {
        window
            .update(cx, |_, window, _| window.activate_window())
            .ok();
    }
}

pub fn open_in_new_window(viewer: &Viewer, cx: &mut App) {
    let desktop = cx.global::<Shell>().desktop.clone();
    let chat = desktop.read(cx).state().chat_in(viewer);
    if let Some(chat) = chat.map(|chat| chat.key.clone()) {
        open_chat_window(chat, cx);
    }
}

pub fn open_chat_window(chat: ChatKey, cx: &mut App) {
    cx.defer(move |cx| {
        apply(Action::OpenChatWindow(chat.clone()), cx);
        let desktop = cx.global::<Shell>().desktop.clone();
        let window = desktop.read(cx).state().window_showing(&chat);
        if let Some(chat) = window.map(|window| window.chat.clone()) {
            show_chat_window(&chat, cx);
        }
    });
}

fn show_chat_window(chat: &ChatKey, cx: &mut App) {
    match cx
        .global::<Shell>()
        .chats
        .get(chat)
        .map(|shown| shown.window)
    {
        Some(Some(window)) => {
            window
                .update(cx, |_, window, _| window.activate_window())
                .ok();
        }
        Some(None) => {}
        None => open_window_of(chat.clone(), true, cx),
    }
}

fn bring_chats_back(cx: &mut App) {
    if !std::mem::take(&mut cx.global_mut::<Shell>().brings_chats_back) {
        return;
    }
    let desktop = cx.global::<Shell>().desktop.clone();
    let windows = desktop.read(cx).state().windows().iter();
    let chats: Vec<_> = windows.map(|window| window.chat.clone()).collect();
    for chat in chats {
        open_window_of(chat, false, cx);
    }
}

fn open_window_of(chat: ChatKey, comes_forward: bool, cx: &mut App) {
    let shell = cx.global_mut::<Shell>();
    if shell.chats.contains_key(&chat) {
        return;
    }
    let others = shell.chats.len();
    shell.chats.insert(chat.clone(), ShownChat::default());
    let desktop = shell.desktop.clone();
    let saved = desktop.read(cx).state().window(&chat);
    let saved = saved.and_then(|window| window.placement.as_ref());
    let (bounds, display) = placement::opening_chat(saved, others, cx);
    let (width, height) = WindowPlacement::MINIMUM_SIZE;
    let options = WindowOptions {
        window_bounds: Some(bounds),
        display_id: display,
        window_min_size: Some(size(px(width), px(height))),
        focus: comes_forward,
        ..window_options()
    };
    let shown = chat.clone();
    let opened = cx.open_window(options, move |window, cx| {
        let view = cx.new(|cx| ChatWindowView::new(desktop, shown.clone(), window, cx));
        if let Some(shown) = cx.global_mut::<Shell>().chats.get_mut(&shown) {
            shown.window = Some(window.window_handle());
            shown.view = Some(view.downgrade());
        }
        if comes_forward {
            window.activate_window();
        }
        cx.new(|cx| Root::new(view, window, cx))
    });
    cx.spawn(async move |cx| {
        let opened = opened.await;
        cx.update(|cx| {
            if let Err(error) = opened {
                eprintln!("Purrdr could not open the chat window / Purrdr 開不了聊天視窗:{error}");
                forget_chat_window(&chat, cx);
            }
            show_menus(cx);
        });
    })
    .detach();
}

fn chat_window_closed(closed: WindowId, cx: &mut App) {
    let mut chats = cx.global::<Shell>().chats.iter();
    let is_closed = |window: AnyWindowHandle| window.window_id() == closed;
    let chat = chats.find(|(_, shown)| shown.window.is_some_and(is_closed));
    let Some(chat) = chat.map(|(chat, _)| chat.clone()) else {
        return;
    };
    if cx.global::<Shell>().is_quitting {
        return;
    }
    forget_chat_window(&chat, cx);
}

fn forget_chat_window(chat: &ChatKey, cx: &mut App) {
    let shell = cx.global_mut::<Shell>();
    shell.chats.remove(chat);
    shell.chat_in_front.take_if(|front| front == chat);
    let desktop = shell.desktop.clone();
    if shell.asks_in == Viewer::Window(chat.clone()) {
        shell.asks_in = Viewer::Main;
        apply(Action::OnTab(TabAct::WindowClosed), cx);
    }
    apply(Action::CloseChatWindow(chat.clone()), cx);
    desktop.update(cx, |desktop, _| desktop.finish_saving());
}

pub fn chat_moved(chat: &ChatKey, window: &Window, cx: &mut App) {
    let Some(placement) = placement::current(window, cx) else {
        return;
    };
    if let Some(shown) = cx.global_mut::<Shell>().chats.get_mut(chat) {
        shown.moved = Some(placement);
    }
}

pub fn looked_at_chat(chat: &ChatKey, window: &Window, cx: &mut App) {
    let shell = cx.global_mut::<Shell>();
    let was = shell.chat_in_front.clone();
    if window.is_window_active() {
        shell.chat_in_front = Some(chat.clone());
    } else {
        shell.chat_in_front.take_if(|front| front == chat);
    }
    let front = shell.chat_in_front.clone();
    if front != was {
        apply_later(Action::LookAtChatWindow(front), cx);
    }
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
            let exports_log = std::mem::take(&mut shell.then_exports_log);
            let asks_to_quit = std::mem::take(&mut shell.then_asks_to_quit);
            let page = shell.then_tells_address.take();
            show_menus(cx);
            ask_what_waits(cx);
            bring_chats_back(cx);
            work_windows::bring_back(cx);
            if opens_settings {
                open_settings(cx);
            }
            if exports_log {
                export_diagnostic_log(cx);
            }
            if let Some(page) = page {
                web_pages::tell_the_address(page, cx);
            }
            if asks_to_quit {
                quit(cx);
            }
        }),
        Err(error) => {
            eprintln!("Purrdr could not open a window / Purrdr 開不了視窗:{error}");
            let language = cx.update(|cx| {
                let desktop = cx.global::<Shell>().desktop.clone();
                desktop.read(cx).state().language
            });
            system_message::show(Text::CannotOpenWindow, language);
            cx.update(quit_now);
        }
    })
    .detach();
}

pub fn open_about(cx: &mut App) {
    if habits(cx).about_window {
        return open_about_window(cx);
    }
    apply(Action::ShowSettingsPage(SettingsPage::About), cx);
    open_settings(cx);
}

pub fn choose_terminal_colors(cx: &mut App) {
    apply(Action::ShowSettingsPage(SettingsPage::Appearance), cx);
    open_settings(cx);
}

fn open_about_window(cx: &mut App) {
    if comes_to_front(cx.global::<Shell>().about, cx) {
        return;
    }
    let desktop = desktop(cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, layout::ABOUT_WINDOW, cx)),
        window_min_size: Some(layout::ABOUT_WINDOW),
        is_minimizable: false,
        is_resizable: false,
        ..window_options()
    };
    cx.open_window(options, move |window, cx| {
        cx.global_mut::<Shell>().about = Some(window.window_handle());
        let view = cx.new(|cx| AboutWindow::new(desktop, window, cx));
        cx.new(|cx| Root::new(view, window, cx))
    })
    .detach_and_log_err(cx);
}

fn comes_to_front(window: Option<AnyWindowHandle>, cx: &mut App) -> bool {
    window.is_some_and(|window| {
        let shown = window.update(cx, |_, window, _| window.activate_window());
        shown.is_ok()
    })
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

pub fn reinstall_host_service(host: HostId, cx: &mut App) {
    cx.defer(|cx| {
        apply(Action::ReinstallHostService(host), cx);
        reopen(cx);
    });
}

pub fn show_new_device(device: NewDeviceKey, cx: &mut App) {
    cx.defer(move |cx| {
        apply(Action::ShowNewDevice(device), cx);
        come_forward(cx);
    });
}

pub fn reload(cx: &mut App) {
    if cx.active_window().is_none() || is_about_in_front(cx) {
        return;
    }
    let state = cx.global::<Shell>().desktop.read(cx).state();
    if let Some(action) = what_reloads(
        in_front(cx).as_ref(),
        work_windows::in_front(cx).as_ref(),
        state,
    ) {
        apply(action, cx);
    }
}

fn what_reloads(
    front: Option<&Viewer>,
    work: Option<&WorkWindow>,
    state: &State,
) -> Option<Action> {
    match work {
        Some(WorkWindow::Files(host)) => {
            let files = state.files_window(host)?;
            let can_reload = files.is_allowed && files.is_reached;
            return can_reload.then(|| Action::OnFiles(host.clone(), FilesAct::Reload));
        }
        Some(WorkWindow::Editor(id)) => {
            let can_reload = state.editor(*id)?.is_reached;
            return can_reload.then_some(Action::OnEditor(*id, EditorAct::Reload));
        }
        Some(WorkWindow::Shell(_)) => return None,
        None => {}
    }
    if let Some(viewer) = front {
        let can_reload = state.can_reload(viewer);
        return can_reload.then(|| Action::Reload(viewer.clone()));
    }
    if state.hosts.is_empty() {
        return None;
    }
    match (state.settings_page, &state.host_page) {
        (SettingsPage::Hosts, Some(host)) => Some(Action::ReloadHost(host.clone())),
        (SettingsPage::Hosts, None) => Some(Action::ReloadHosts),
        (SettingsPage::Usage, _) => Some(Action::ReloadUsage),
        _ => None,
    }
}

fn is_about_in_front(cx: &App) -> bool {
    let about = cx.global::<Shell>().about;
    about.is_some() && about == cx.active_window()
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
            show_host_page(host, cx);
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

pub fn export_diagnostic_log(cx: &mut App) {
    cx.defer(|cx| {
        reopen(cx);
        let Some(main) = cx.global::<Shell>().main else {
            cx.global_mut::<Shell>().then_exports_log = true;
            return;
        };
        main.update(cx, |_, window, cx| diagnostic_view::open(window, cx))
            .ok();
    });
}

pub fn open_general_settings(cx: &mut App) {
    cx.defer(|cx| {
        apply(Action::ShowSettingsPage(SettingsPage::General), cx);
        open_settings(cx);
    });
}

pub fn open_settings(cx: &mut App) {
    if comes_to_front(cx.global::<Shell>().settings, cx) {
        return;
    }
    let desktop = desktop(cx);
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

pub fn toggle_chat_panel(cx: &mut App) {
    let state = cx.global::<Shell>().desktop.read(cx).state();
    if state.has_panel() {
        apply(Action::ToggleChatPanel, cx);
    }
}

pub fn toggle_sidebar(cx: &mut App) {
    if let Some(columns) = main_columns(cx) {
        apply(Action::ToggleSidebar(columns), cx);
    }
}
