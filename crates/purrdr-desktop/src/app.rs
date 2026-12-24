use gpui_kit::base::Root;
use gpui_kit::component::set_locale;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyWindowHandle, App, Entity, Global, WeakEntity, Window, WindowBounds, WindowOptions, px, size,
};
use purrdr_desktop_core::{Action, Columns, Desktop, Language, State, WindowPlacement};

use crate::main_window::MainWindow;
use crate::menus::{
    self, CloseWindow, FullScreen, HideOthers, HidePurrdr, Minimize, OpenAbout, OpenSettings, Quit,
    ShowAll, ToggleSidebar, Zoom,
};
use crate::parts::window_options;
use crate::settings_window::{Category, SettingsWindow};
use crate::{layout, placement, theme};

struct Shell {
    desktop: Entity<Desktop>,
    main: Option<AnyWindowHandle>,
    settings: Option<(AnyWindowHandle, WeakEntity<SettingsWindow>)>,
    moved: Option<WindowPlacement>,
}

impl Global for Shell {}

pub fn start(desktop: Desktop, cx: &mut App) {
    gpui_kit::init(cx);
    let mut shown = desktop.state().clone();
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

fn show_choices(state: &State, cx: &mut App) {
    set_locale(match state.language {
        Language::English => "en",
        Language::TraditionalChinese => "zh-TW",
    });
    theme::apply(state.appearance, cx);
    menus::show(state.language, cx);
}

fn listen(cx: &mut App) {
    menus::bind_keys(cx);
    cx.on_action(|_: &ToggleSidebar, cx| cx.defer(toggle_sidebar));
    cx.on_action(|_: &OpenSettings, cx| cx.defer(|cx| open_settings(None, cx)));
    cx.on_action(|_: &OpenAbout, cx| cx.defer(|cx| open_settings(Some(Category::About), cx)));
    cx.on_action(|_: &CloseWindow, cx| in_front(cx, Window::remove_window));
    cx.on_action(|_: &Minimize, cx| in_front(cx, |window| window.minimize_window()));
    cx.on_action(|_: &Zoom, cx| in_front(cx, |window| window.zoom_window()));
    cx.on_action(|_: &FullScreen, cx| in_front(cx, |window| window.toggle_fullscreen()));
    cx.on_action(|_: &HidePurrdr, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_window_closed(|cx, closed| {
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
        Ok(window) => cx.update(|cx| cx.global_mut::<Shell>().main = Some(window.into())),
        Err(error) => {
            eprintln!("Purrdr 開不了視窗:{error}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}

fn open_settings(category: Option<Category>, cx: &mut App) {
    if let Some((window, view)) = cx.global::<Shell>().settings.clone() {
        let shown = window.update(cx, |_, window, cx| {
            window.activate_window();
            if let Some(category) = category {
                view.update(cx, |view, cx| view.show(category, cx)).ok();
            }
        });
        if shown.is_ok() {
            return;
        }
    }
    let desktop = cx.global::<Shell>().desktop.clone();
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, layout::SETTINGS_WINDOW, cx)),
        window_min_size: Some(layout::SETTINGS_WINDOW_MINIMUM),
        ..window_options()
    };
    cx.open_window(options, move |window, cx| {
        let view = cx.new(|cx| {
            SettingsWindow::new(desktop, category.unwrap_or(Category::General), window, cx)
        });
        let handle = window.window_handle();
        cx.global_mut::<Shell>().settings = Some((handle, view.downgrade()));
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
