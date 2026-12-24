use gpui_kit::base::Root;
use gpui_kit::component::set_locale;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyWindowHandle, App, Entity, Global, Window, WindowBounds, WindowOptions, px, size,
};
use purrdr_desktop_core::{
    Action, Columns, Desktop, Language, SettingsPage, State, WindowPlacement,
};

use crate::main_window::MainWindow;
use crate::menus::{
    self, AddHost, CloseWindow, FullScreen, HideOthers, HidePurrdr, InFront, Minimize, OpenAbout,
    OpenHosts, OpenSettings, Quit, ShowAll, ToggleSidebar, Zoom,
};
use crate::parts::window_options;
use crate::settings_window::SettingsWindow;
use crate::{layout, placement, theme};

struct Shell {
    desktop: Entity<Desktop>,
    main: Option<AnyWindowHandle>,
    settings: Option<AnyWindowHandle>,
    moved: Option<WindowPlacement>,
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
        settings: None,
        moved: None,
    });
    show_choices(&shown, cx);
    cx.observe(&desktop, move |desktop, cx| {
        let state = desktop.read(cx).state().clone();
        if (state.language, state.appearance) != (shown.language, shown.appearance) {
            show_choices(&state, cx);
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
        let language = shell.desktop.read(cx).state().language;
        let window = cx
            .active_window()
            .filter(|window| cx.windows().contains(window));
        let in_front = match window {
            Some(window) if main == Some(window) => InFront::Main,
            Some(_) => InFront::Settings,
            None => InFront::Nothing,
        };
        menus::show(language, in_front, cx);
    });
}

fn listen(cx: &mut App) {
    menus::bind_keys(cx);
    cx.on_action(|_: &ToggleSidebar, cx| cx.defer(toggle_sidebar));
    cx.on_action(|_: &OpenSettings, cx| cx.defer(open_settings));
    cx.on_action(|_: &OpenAbout, cx| cx.defer(open_about));
    cx.on_action(|_: &OpenHosts, cx| cx.defer(open_hosts));
    cx.on_action(|_: &AddHost, cx| cx.defer(add_host));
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
            keep_placement(cx);
            if !cfg!(target_os = "macos") {
                cx.quit();
            }
        }
    })
    .detach();
    cx.on_app_quit(|cx| {
        keep_placement(cx);
        async {}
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

pub fn system_appearance_changed(cx: &mut App) {
    let desktop = cx.global::<Shell>().desktop.clone();
    theme::refresh(desktop.read(cx).state().appearance, cx);
}

fn keep_placement(cx: &mut App) {
    if let Some(placement) = cx.global_mut::<Shell>().moved.take() {
        apply(Action::PlaceWindow(placement), cx);
    }
}

fn in_front(cx: &mut App, action: impl FnOnce(&mut Window) + 'static) {
    cx.defer(|cx| {
        if let Some(window) = cx.active_window() {
            window.update(cx, |_, window, _| action(window)).ok();
        }
    });
}

fn main_in_front(cx: &mut App, action: impl FnOnce(&mut Window) + 'static) {
    let main = cx.global::<Shell>().main;
    in_front(cx, move |window| {
        if main == Some(window.window_handle()) {
            action(window);
        }
    });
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
        cx.new(|cx| Root::new(view, window, cx))
    });
    cx.spawn(async move |cx| match opened.await {
        Ok(window) => cx.update(|cx| {
            cx.global_mut::<Shell>().main = Some(window.into());
            show_menus(cx);
        }),
        Err(error) => {
            eprintln!("Purrdr 開不了視窗:{error}");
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
    let Some(main) = cx.global::<Shell>().main else {
        return;
    };
    let Ok(width) = main.update(cx, |_, window, _| window.viewport_size().width.as_f32()) else {
        return;
    };
    apply(Action::ToggleSidebar(Columns::for_width(width)), cx);
}
