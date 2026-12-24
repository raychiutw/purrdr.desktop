use std::time::Duration;

use gpui_kit::base::{Root, TextSelection};
use gpui_kit::component::input::{AnyInputState, InputState, TextareaState};
use gpui_kit::component::{WindowExt as _, set_locale};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyWindowHandle, App, Context, Entity, Global, WeakEntity, Window, WindowBounds, WindowOptions,
    px, size,
};
use purrdr_desktop_core::{
    Action, ChatKey, Columns, Desktop, Language, OpenedAgain, Place, SettingsPage, State, Step,
    Text, WindowPlacement,
};

use crate::conversation_view::ConversationView;
use crate::main_window::MainWindow;
use crate::menus::{
    self, AddHost, Chats, CloseWindow, FullScreen, HideOthers, HidePurrdr, InFront, LatestMessage,
    Minimize, NextChat, OpenAbout, OpenHelp, OpenHosts, OpenSettings, PageDown, PageUp,
    PreviousChat, Quit, ReportProblem, SearchChats, ShowAll, TogglePin, ToggleSidebar,
    ToggleTerminal, Zoom,
};
use crate::parts::window_options;
use crate::settings_window::SettingsWindow;
use crate::terminal_view::TerminalView;
use crate::{layout, placement, system_message, theme};

const HELP: &str = "https://github.com/raychiutw/purrdr.desktop#readme";
const PROBLEMS: &str = "https://github.com/raychiutw/purrdr.desktop/issues";
const LETTING_GO: Duration = Duration::from_millis(150);

struct Shell {
    desktop: Entity<Desktop>,
    main: Option<AnyWindowHandle>,
    view: Option<WeakEntity<MainWindow>>,
    settings: Option<AnyWindowHandle>,
    searches: bool,
    can_copy: bool,
    moved: Option<WindowPlacement>,
    left_at: Option<(ChatKey, Option<Place>)>,
}

impl Global for Shell {}

pub fn start(mut desktop: Desktop, cx: &mut App) {
    gpui_kit::init(cx);
    let mut shown = desktop.state().clone();
    let updates = desktop.take_updates();
    let desktop = cx.new(|_| desktop);
    cx.set_global(Shell {
        desktop: desktop.clone(),
        main: None,
        view: None,
        settings: None,
        searches: false,
        can_copy: false,
        moved: None,
        left_at: None,
    });
    show_choices(&shown, cx);
    cx.observe(&desktop, move |desktop, cx| {
        let state = desktop.read(cx).state().clone();
        if (state.language, state.appearance) != (shown.language, shown.appearance) {
            show_choices(&state, cx);
        } else if Chats::of(&state) != Chats::of(&shown) {
            show_menus(cx);
        }
        shown = state;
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
    open_main_window(cx);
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
        let (language, chats, can_copy) = (state.language, Chats::of(state), shell.can_copy);
        let window = cx
            .active_window()
            .filter(|window| cx.windows().contains(window));
        let in_front = match window {
            Some(window) if main == Some(window) => InFront::Main,
            Some(_) => InFront::Settings,
            None => InFront::Nothing,
        };
        let can_copy = can_copy && window.is_some();
        menus::show(language, chats, in_front, can_copy, cx);
    });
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
    menus::bind_keys(cx);
    cx.on_action(|_: &ToggleSidebar, cx| cx.defer(toggle_sidebar));
    cx.on_action(|_: &OpenSettings, cx| cx.defer(open_settings));
    cx.on_action(|_: &OpenAbout, cx| cx.defer(open_about));
    cx.on_action(|_: &OpenHosts, cx| cx.defer(open_hosts));
    cx.on_action(|_: &AddHost, cx| cx.defer(add_host));
    cx.on_action(|_: &OpenHelp, cx| cx.open_url(HELP));
    cx.on_action(|_: &ReportProblem, cx| cx.open_url(PROBLEMS));
    cx.on_action(|_: &SearchChats, cx| cx.defer(search_chats));
    cx.on_action(|_: &NextChat, cx| in_main(cx, |_, cx| apply(Action::StepChat(Step::Next), cx)));
    cx.on_action(|_: &PreviousChat, cx| {
        in_main(cx, |_, cx| apply(Action::StepChat(Step::Previous), cx));
    });
    cx.on_action(|_: &PageUp, cx| in_conversation(cx, |view, cx| view.turn_page(-1., cx)));
    cx.on_action(|_: &PageDown, cx| in_conversation(cx, |view, cx| view.turn_page(1., cx)));
    cx.on_action(|_: &LatestMessage, cx| in_conversation(cx, ConversationView::go_to_latest));
    cx.on_action(|_: &TogglePin, cx| in_main(cx, |_, cx| toggle_pin(cx)));
    cx.on_action(|_: &ToggleTerminal, cx| in_main(cx, |_, cx| toggle_terminal(cx)));
    cx.on_action(|_: &CloseWindow, cx| in_front(cx, Window::remove_window));
    cx.on_action(|_: &Minimize, cx| main_in_front(cx, |window| window.minimize_window()));
    cx.on_action(|_: &Zoom, cx| main_in_front(cx, |window| window.zoom_window()));
    cx.on_action(|_: &FullScreen, cx| main_in_front(cx, |window| window.toggle_fullscreen()));
    cx.on_action(|_: &HidePurrdr, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_window_closed(|cx, closed| {
        show_menus(cx);
        let main = cx.global::<Shell>().main;
        if main.is_some_and(|main| main.window_id() == closed) {
            cx.global_mut::<Shell>().main = None;
            keep_places(cx);
            apply(Action::SeeTerminal(false), cx);
            if !cfg!(target_os = "macos") {
                cx.quit();
            }
        }
    })
    .detach();
    cx.on_app_quit(|cx| {
        keep_places(cx);
        let desktop = cx.global::<Shell>().desktop.clone();
        let in_terminal = desktop.read(cx).state().terminal().is_some();
        apply(Action::SeeTerminal(false), cx);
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
            cx.update(|cx| {
                reopen(cx);
                cx.activate(true);
            });
        }
    })
    .detach();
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

fn in_front(cx: &mut App, action: impl FnOnce(&mut Window) + 'static) {
    cx.defer(|cx| {
        if let Some(window) = cx.active_window() {
            window.update(cx, |_, window, _| action(window)).ok();
        }
    });
}

fn main_in_front(cx: &mut App, action: impl FnOnce(&mut Window) + 'static) {
    in_main(cx, |window, _| action(window));
}

fn in_main(cx: &mut App, action: impl FnOnce(&mut Window, &mut App) + 'static) {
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

fn toggle_pin(cx: &mut App) {
    let desktop = cx.global::<Shell>().desktop.clone();
    let selected = desktop.read(cx).state().selected_chat();
    if let Some(chat) = selected.map(|chat| chat.key.clone()) {
        apply(Action::TogglePin(chat), cx);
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

fn search_chats(cx: &mut App) {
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
            cx.global_mut::<Shell>().main = Some(window.into());
            show_menus(cx);
        }),
        Err(error) => {
            eprintln!("Purrdr 開不了視窗:{error}");
            let language = cx.update(|cx| {
                let desktop = cx.global::<Shell>().desktop.clone();
                desktop.read(cx).state().language
            });
            system_message::show(Text::CannotOpenWindow.in_language(language));
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}

fn open_about(cx: &mut App) {
    apply(Action::ShowSettingsPage(SettingsPage::About), cx);
    open_settings(cx);
}

fn open_hosts(cx: &mut App) {
    apply(Action::ShowSettingsPage(SettingsPage::Hosts), cx);
    open_settings(cx);
}

fn add_host(cx: &mut App) {
    apply(Action::AddHost, cx);
    reopen(cx);
}

fn open_settings(cx: &mut App) {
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

fn toggle_sidebar(cx: &mut App) {
    if let Some(columns) = main_columns(cx) {
        apply(Action::ToggleSidebar(columns), cx);
    }
}
