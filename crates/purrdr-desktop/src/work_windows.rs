use std::collections::HashMap;

use gpui_kit::base::Root;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyWindowHandle, App, Context, Entity, Global, Pixels, Size, WeakEntity, Window, WindowId,
    WindowOptions, px, size,
};
use purrdr_desktop_core::{
    Action, Desktop, EditorAct, EditorId, FileToOpen, HostId, OpenHow, ShellAct, ShellKey,
    ShellWindow, State, Text, WindowPlacement,
};

use crate::files_window::FilesWindowView;
use crate::keys::LookWithKey;
use crate::parts::{Words, window_options};
use crate::shell_window::ShellWindowView;
use crate::terminal_view::TerminalView;
use crate::text_editor_view::TextEditorView;
use crate::{app, layout, placement, system_message, system_panels};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum WorkWindow {
    Files(HostId),
    Editor(EditorId),
    Shell(ShellKey),
}

#[derive(Clone)]
enum Shown {
    Files(WeakEntity<FilesWindowView>),
    Editor(WeakEntity<TextEditorView>),
    Shell(WeakEntity<ShellWindowView>),
}

#[derive(Default)]
struct Opened {
    window: Option<AnyWindowHandle>,
    shown: Option<Shown>,
    times_asked: u64,
    moved: Option<WindowPlacement>,
    is_full_screen: bool,
    is_closing: bool,
}

#[derive(Default)]
struct WorkWindows {
    opened: HashMap<WorkWindow, Opened>,
    brings_back: bool,
}

impl Global for WorkWindows {}

impl WorkWindow {
    pub fn all(state: &State) -> Vec<Self> {
        asked(state).into_iter().map(|(which, _)| which).collect()
    }

    pub fn name(&self, state: &State) -> Option<String> {
        let words = Words(state.language);
        match self {
            Self::Files(host) => {
                let files = state.files_window(host)?;
                Some(words.about(Text::FilesOnHost, &files.host_name))
            }
            Self::Editor(id) => {
                let editor = state.editor(*id)?;
                Some(if editor.is_changed {
                    words.about(Text::EditedInMenu, &editor.name)
                } else {
                    editor.name.clone()
                })
            }
            Self::Shell(key) => Some(shell_title(state.shell_window(key)?, &words)),
        }
    }

    fn size(&self) -> Size<Pixels> {
        match self {
            Self::Files(_) => layout::FILES_WINDOW,
            Self::Editor(_) => layout::EDITOR_WINDOW,
            Self::Shell(_) => layout::SHELL_WINDOW,
        }
    }

    fn close(&self) -> Action {
        match self {
            Self::Files(host) => Action::CloseFiles(host.clone()),
            Self::Editor(id) => Action::OnEditor(*id, EditorAct::Close),
            Self::Shell(key) => Action::OnShell(key.host().clone(), ShellAct::Close(key.clone())),
        }
    }
}

pub fn shell_name(number: usize, words: &Words) -> String {
    match number {
        0 => words.get(Text::LoginShell).to_owned(),
        number => words
            .get(Text::ShellNumbered)
            .replace("{number}", &number.to_string()),
    }
}

pub fn shell_title(shell: &ShellWindow, words: &Words) -> String {
    let title = words.get(Text::ShellOnHost);
    let title = title.replace("{shell}", &shell_name(shell.number, words));
    title.replace("{host}", &shell.host_name)
}

fn asked(state: &State) -> Vec<(WorkWindow, u64)> {
    let files = state.files_windows.iter();
    let files = files.map(|files| (WorkWindow::Files(files.host.clone()), files.times_asked));
    let shells = state.shell_windows.iter();
    let shells = shells.map(|shell| (WorkWindow::Shell(shell.key.clone()), shell.times_asked));
    let editors = state.editors.iter();
    let editors = editors.map(|editor| (WorkWindow::Editor(editor.id), editor.times_asked));
    files.chain(shells).chain(editors).collect()
}

pub fn start(cx: &mut App) {
    cx.set_global(WorkWindows {
        brings_back: true,
        ..Default::default()
    });
}

pub fn bring_back(cx: &mut App) {
    if std::mem::take(&mut cx.global_mut::<WorkWindows>().brings_back) {
        keep_up(cx);
    }
}

pub fn keep_up(cx: &mut App) {
    if app::is_quitting(cx) {
        return;
    }
    let desktop = app::desktop(cx);
    let wanted = asked(desktop.read(cx).state());
    let opened = &mut cx.global_mut::<WorkWindows>().opened;
    let mut gone = Vec::new();
    for (which, kept) in opened.iter_mut() {
        let is_wanted = wanted.iter().any(|(wanted, _)| wanted == which);
        if !is_wanted && !kept.is_closing && kept.window.is_some() {
            kept.is_closing = true;
            gone.extend(kept.window);
        }
    }
    for window in gone {
        window
            .update(cx, |_, window, _| window.remove_window())
            .ok();
    }
    for (which, times_asked) in wanted {
        let waits = matches!(which, WorkWindow::Files(_)) && times_asked == 0;
        let shell = cx.global_mut::<WorkWindows>();
        match shell.opened.get_mut(&which) {
            Some(kept) if kept.is_closing => {}
            Some(kept) => {
                if std::mem::replace(&mut kept.times_asked, times_asked) != times_asked {
                    show(&which, cx);
                }
            }
            None if waits && shell.brings_back => {}
            None => open(which, times_asked, !waits, cx),
        }
    }
    let fetched = desktop.update(cx, |desktop, _| desktop.take_files_to_open());
    for file in fetched {
        open_file(file, cx);
    }
}

fn open_file(file: FileToOpen, cx: &mut App) {
    if file.how != OpenHow::QuickLook {
        return cx.open_with_system(&file.path);
    }
    if let Some(window) = window_of(&WorkWindow::Files(file.host), cx) {
        window
            .update(cx, |_, window, _| {
                window.preview_file(&file.path, &LookWithKey);
            })
            .ok();
    }
}

fn open(which: WorkWindow, times_asked: u64, comes_forward: bool, cx: &mut App) {
    let shell = cx.global_mut::<WorkWindows>();
    let others = shell.opened.len();
    let kept = Opened {
        times_asked,
        ..Default::default()
    };
    shell.opened.insert(which.clone(), kept);
    let desktop = app::desktop(cx);
    let state = desktop.read(cx).state();
    let saved = match &which {
        WorkWindow::Files(host) => state.files_window(host),
        WorkWindow::Editor(_) | WorkWindow::Shell(_) => None,
    };
    let saved = saved.and_then(|files| files.placement.as_ref());
    let (bounds, display) = placement::opening_beside(saved, which.size(), others, cx);
    let (width, height) = WindowPlacement::MINIMUM_SIZE;
    let options = WindowOptions {
        window_bounds: Some(bounds),
        display_id: display,
        window_min_size: Some(size(px(width), px(height))),
        focus: comes_forward,
        ..window_options()
    };
    let shown = which.clone();
    let opened = cx.open_window(options, move |window, cx| {
        let (view, seen) = view_of(&shown, desktop, window, cx);
        if let Some(kept) = cx.global_mut::<WorkWindows>().opened.get_mut(&shown) {
            kept.window = Some(window.window_handle());
            kept.shown = Some(seen);
        }
        if comes_forward {
            window.activate_window();
        }
        view
    });
    cx.spawn(async move |cx| {
        let opened = opened.await;
        if let Err(error) = &opened {
            eprintln!("Purrdr could not open a window / Purrdr 開不了視窗:{error}");
            let language = cx.update(|cx| app::desktop(cx).read(cx).state().language);
            system_message::show(Text::CannotOpenWindow, language);
        }
        cx.update(|cx| {
            if opened.is_err() {
                cx.global_mut::<WorkWindows>().opened.remove(&which);
                app::apply(which.close(), cx);
            } else {
                keep_up(cx);
            }
            app::show_menus(cx);
        });
    })
    .detach();
}

fn view_of(
    which: &WorkWindow,
    desktop: Entity<Desktop>,
    window: &mut Window,
    cx: &mut App,
) -> (Entity<Root>, Shown) {
    match which.clone() {
        WorkWindow::Files(host) => {
            let view = cx.new(|cx| FilesWindowView::new(desktop, host, window, cx));
            let shown = Shown::Files(view.downgrade());
            (cx.new(|cx| Root::new(view, window, cx)), shown)
        }
        WorkWindow::Editor(id) => {
            let view = cx.new(|cx| TextEditorView::new(desktop, id, window, cx));
            let shown = Shown::Editor(view.downgrade());
            (cx.new(|cx| Root::new(view, window, cx)), shown)
        }
        WorkWindow::Shell(key) => {
            let view = cx.new(|cx| ShellWindowView::new(desktop, key, window, cx));
            let shown = Shown::Shell(view.downgrade());
            (cx.new(|cx| Root::new(view, window, cx)), shown)
        }
    }
}

pub fn follow<V: 'static>(which: WorkWindow, window: &mut Window, cx: &mut Context<V>) {
    let moved = which.clone();
    cx.observe_window_bounds(window, move |_, window, cx| {
        let place = placement::current(window, cx);
        let opened = &mut cx.global_mut::<WorkWindows>().opened;
        if let Some((kept, place)) = opened.get_mut(&moved).zip(place) {
            kept.moved = Some(place);
        }
    })
    .detach();
    cx.observe_window_appearance(window, |_, _, cx| app::system_appearance_changed(cx))
        .detach();
    cx.observe_window_activation(window, |_, _, cx| {
        app::system_appearance_changed(cx);
        app::show_menus(cx);
        cx.notify();
    })
    .detach();
    system_panels::leave_out_of_window_menu(window);
    window.on_window_should_close(cx, move |_, cx| {
        let is_known = WorkWindow::all(app::desktop(cx).read(cx).state()).contains(&which);
        if is_known && !app::is_quitting(cx) {
            let which = which.clone();
            cx.spawn(async move |cx| cx.update(|cx| ask_to_close(&which, cx)))
                .detach();
            return false;
        }
        true
    });
}

pub fn close(window: &mut Window, cx: &mut App) {
    match which_is(window.window_handle(), cx) {
        Some(which) => ask_to_close(&which, cx),
        None => window.remove_window(),
    }
}

fn ask_to_close(which: &WorkWindow, cx: &mut App) {
    keep_place(which, cx);
    app::apply_later(which.close(), cx);
}

fn keep_place(which: &WorkWindow, cx: &mut App) {
    let WorkWindow::Files(host) = which else {
        return;
    };
    let kept = cx.global_mut::<WorkWindows>().opened.get_mut(which);
    if let Some(place) = kept.and_then(|kept| kept.moved.take()) {
        app::apply_later(Action::PlaceFiles(host.clone(), place), cx);
    }
}

pub fn places_to_keep(cx: &mut App) -> Vec<Action> {
    let opened = cx.global_mut::<WorkWindows>().opened.iter_mut();
    let places = opened.filter_map(|(which, kept)| match which {
        WorkWindow::Files(host) => Some(Action::PlaceFiles(host.clone(), kept.moved.take()?)),
        WorkWindow::Editor(_) | WorkWindow::Shell(_) => None,
    });
    places.collect()
}

pub fn closed(closed: WindowId, cx: &mut App) {
    let mut opened = cx.global::<WorkWindows>().opened.iter();
    let is_closed = |window: AnyWindowHandle| window.window_id() == closed;
    let which = opened.find(|(_, kept)| kept.window.is_some_and(is_closed));
    let Some(which) = which.map(|(which, _)| which.clone()) else {
        return;
    };
    if app::is_quitting(cx) {
        return;
    }
    cx.global_mut::<WorkWindows>().opened.remove(&which);
    keep_up(cx);
}

pub fn has_any(cx: &App) -> bool {
    !cx.global::<WorkWindows>().opened.is_empty()
}

fn which_is(window: AnyWindowHandle, cx: &App) -> Option<WorkWindow> {
    let mut opened = cx.global::<WorkWindows>().opened.iter();
    let which = opened.find(|(_, kept)| kept.window == Some(window));
    which.map(|(which, _)| which.clone())
}

pub fn in_front(cx: &App) -> Option<WorkWindow> {
    which_is(cx.active_window()?, cx)
}

fn window_of(which: &WorkWindow, cx: &App) -> Option<AnyWindowHandle> {
    cx.global::<WorkWindows>().opened.get(which)?.window
}

pub fn show(which: &WorkWindow, cx: &mut App) {
    if let Some(window) = window_of(which, cx) {
        window
            .update(cx, |_, window, _| window.activate_window())
            .ok();
    }
}

pub fn is_full_screen(which: &WorkWindow, cx: &App) -> bool {
    let kept = cx.global::<WorkWindows>().opened.get(which);
    kept.is_some_and(|kept| kept.is_full_screen)
}

pub fn looks_like(which: &WorkWindow, window: &Window, cx: &mut App) {
    let is_full_screen = window.is_fullscreen();
    let Some(kept) = cx.global_mut::<WorkWindows>().opened.get_mut(which) else {
        return;
    };
    if std::mem::replace(&mut kept.is_full_screen, is_full_screen) != is_full_screen {
        app::show_menus(cx);
    }
}

fn shown_in_front(cx: &App) -> Option<(Shown, AnyWindowHandle)> {
    let front = in_front(cx)?;
    let kept = cx.global::<WorkWindows>().opened.get(&front)?;
    kept.shown.clone().zip(kept.window)
}

pub fn on_files(
    cx: &mut App,
    action: impl FnOnce(&mut FilesWindowView, &mut Window, &mut Context<FilesWindowView>) + 'static,
) {
    cx.defer(|cx| {
        if let Some((Shown::Files(view), window)) = shown_in_front(cx) {
            window
                .update(cx, |_, window, cx| {
                    view.update(cx, |view, cx| action(view, window, cx)).ok();
                })
                .ok();
        }
    });
}

pub fn on_editor(
    cx: &mut App,
    action: impl FnOnce(&mut TextEditorView, &mut Window, &mut Context<TextEditorView>) + 'static,
) {
    cx.defer(|cx| {
        if let Some((Shown::Editor(view), window)) = shown_in_front(cx) {
            window
                .update(cx, |_, window, cx| {
                    view.update(cx, |view, cx| action(view, window, cx)).ok();
                })
                .ok();
        }
    });
}

pub fn terminal_of(shell: &ShellKey, cx: &App) -> Option<Entity<TerminalView>> {
    let which = WorkWindow::Shell(shell.clone());
    match cx
        .global::<WorkWindows>()
        .opened
        .get(&which)?
        .shown
        .as_ref()?
    {
        Shown::Shell(view) => Some(view.upgrade()?.read(cx).terminal()),
        Shown::Files(_) | Shown::Editor(_) => None,
    }
}
