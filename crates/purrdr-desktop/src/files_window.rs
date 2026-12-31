use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{InputEvent, InputState, SelectAll};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, ClipboardItem, Context, Entity, ExternalPaths, FocusHandle, KeyDownEvent,
    PathPromptOptions, ScrollStrategy, Subscription, Task, UniformListScrollHandle, Window,
};
use purrdr_desktop_core::{
    Desktop, FileSelect, FilesAct, FilesWindow, HostId, NeedsUpdate, Text, Typed, VersionGap,
};

use crate::files_parts::act;
use crate::files_questions::FilesQuestions;
use crate::keys::{LookWithKey, MoveInFiles, OpenWithKey, RenameWithKey};
use crate::parts::Words;
use crate::system::habits;
use crate::work_windows::{self, WorkWindow};
use crate::{app, files_look};

pub const CONTEXT: &str = "FileList";
pub const WINDOW: &str = "FilesWindow";
pub const NAMING: &str = "NamingFile";

const SLOW: Duration = Duration::from_secs(1);
const TYPING: Duration = Duration::from_secs(1);
const TELLS_WHAT_WAS_DONE: Duration = Duration::from_secs(8);

pub struct NamingInput {
    path: String,
    pub input: Entity<InputState>,
    _heard: Subscription,
}

struct Typing {
    text: String,
    at: Instant,
}

#[derive(Clone, PartialEq)]
pub struct Dropping {
    pub count: usize,
    pub folder: Option<String>,
}

pub struct FilesWindowView {
    desktop: Entity<Desktop>,
    host: HostId,
    title: String,
    folder: Option<String>,
    at: Option<String>,
    pub list: FocusHandle,
    pub sidebar: FocusHandle,
    pub scroll: UniformListScrollHandle,
    pub search: Entity<InputState>,
    pub naming: Option<NamingInput>,
    pub shows_transfers: bool,
    pub shows_under_way: bool,
    pub dropping: Option<Dropping>,
    pub shows_search: bool,
    pub refused_drop: Option<Task<()>>,
    pub pressed_row: Rc<Cell<Option<bool>>>,
    typing: Option<Typing>,
    was_under_way: bool,
    had_outcome: bool,
    later: Option<Task<()>>,
    clears: Option<Task<()>>,
    _questions: Entity<FilesQuestions>,
    _searched: Subscription,
}

impl FilesWindowView {
    pub fn new(
        desktop: Entity<Desktop>,
        host: HostId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let words = Words(desktop.read(cx).state().language);
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder(words.get(Text::SearchFolder)));
        let searched = cx.subscribe(&search, |this, search, event, cx| match event {
            InputEvent::Change => {
                let search = Typed::new(search.read(cx).value().as_str());
                act(&this.host, FilesAct::Search(search), cx);
            }
            InputEvent::Focus => {
                this.shows_search = true;
                cx.notify();
            }
            InputEvent::Blur => {
                this.shows_search = false;
                cx.notify();
            }
            _ => {}
        });
        let questions = cx.new(|cx| FilesQuestions::new(desktop.clone(), host.clone(), window, cx));
        cx.observe_in(&desktop, window, |this, _, window, cx| {
            this.changed(window, cx);
        })
        .detach();
        work_windows::follow(WorkWindow::Files(host.clone()), window, cx);
        let list = cx.focus_handle().tab_stop(true);
        list.focus(window, cx);
        let mut this = Self {
            desktop,
            host,
            title: String::new(),
            folder: None,
            at: None,
            list,
            sidebar: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            search,
            naming: None,
            shows_transfers: false,
            shows_under_way: false,
            dropping: None,
            shows_search: false,
            refused_drop: None,
            pressed_row: Rc::default(),
            typing: None,
            was_under_way: false,
            had_outcome: false,
            later: None,
            clears: None,
            _questions: questions,
            _searched: searched,
        };
        this.changed(window, cx);
        this
    }

    pub fn shown(&self, cx: &App) -> Option<FilesWindow> {
        self.desktop
            .read(cx)
            .state()
            .files_window(&self.host)
            .cloned()
    }

    fn words(&self, cx: &App) -> Words {
        Words(self.desktop.read(cx).state().language)
    }

    fn act(&self, wanted: FilesAct, cx: &mut App) {
        act(&self.host, wanted, cx);
    }

    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shown) = self.shown(cx) else {
            return;
        };
        let title = self.words(cx).about(Text::FilesOnHost, &shown.host_name);
        if title != self.title {
            window.set_window_title(&title);
            self.title = title;
        }
        if shown.folder != self.folder {
            self.folder.clone_from(&shown.folder);
            self.typing = None;
            if shown.search.is_empty() && !self.search.read(cx).value().is_empty() {
                self.search
                    .update(cx, |search, cx| search.set_value("", window, cx));
            }
        }
        if shown.at != self.at {
            self.at.clone_from(&shown.at);
            let place = shown.at.as_ref().and_then(|at| {
                let mut items = shown.items.iter();
                items.position(|item| item.path == *at)
            });
            if let Some(place) = place {
                self.scroll.scroll_to_item(place, ScrollStrategy::Nearest);
            }
        }
        self.keep_naming(&shown, window, cx);
        self.keep_news(&shown, cx);
        self.shows_transfers &= !shown.transfers.is_empty();
        cx.notify();
    }

    fn keep_naming(&mut self, shown: &FilesWindow, window: &mut Window, cx: &mut Context<Self>) {
        let Some(naming) = &shown.naming else {
            if self.naming.take().is_some() {
                self.list.focus(window, cx);
            }
            return;
        };
        let known = self.naming.as_ref().map(|known| &known.path);
        if known == Some(&naming.path) {
            return;
        }
        let item = shown.items.iter().find(|item| item.path == naming.path);
        let is_folder = item.is_some_and(|item| item.is_folder);
        let stem = naming.name.rfind('.').filter(|at| *at > 0 && !is_folder);
        let stem = stem.unwrap_or(naming.name.len());
        let input = cx.new(|cx| InputState::new(window, cx).default_value(naming.name.clone()));
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.set_selected_range(0..stem, cx);
        });
        let heard = cx.subscribe(&input, |this, input, event, cx| {
            if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                let naming = this.shown(cx).and_then(|shown| shown.naming);
                if naming.is_some_and(|naming| !naming.is_under_way) {
                    let name = Typed::new(input.read(cx).value().as_str());
                    this.act(FilesAct::Name(name), cx);
                }
            }
        });
        self.naming = Some(NamingInput {
            path: naming.path.clone(),
            input,
            _heard: heard,
        });
    }

    fn keep_news(&mut self, shown: &FilesWindow, cx: &mut Context<Self>) {
        let is_under_way = shown.under_way.is_some();
        if std::mem::replace(&mut self.was_under_way, is_under_way) != is_under_way {
            self.shows_under_way = false;
            self.later = is_under_way.then(|| {
                let slow = cx.background_executor().timer(SLOW);
                cx.spawn(async move |this, cx| {
                    slow.await;
                    this.update(cx, |this, cx| {
                        this.shows_under_way = true;
                        cx.notify();
                    })
                    .ok();
                })
            });
        }
        let outcome = shown.outcome.as_ref();
        let has_outcome = outcome.is_some_and(|outcome| outcome.not_done.is_empty());
        if std::mem::replace(&mut self.had_outcome, has_outcome) != has_outcome {
            self.clears = has_outcome.then(|| {
                let told = cx.background_executor().timer(TELLS_WHAT_WAS_DONE);
                let host = self.host.clone();
                cx.spawn(async move |_, cx| {
                    told.await;
                    cx.update(|cx| act(&host, FilesAct::DismissOutcome, cx));
                })
            });
        }
    }

    pub fn back(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.act(FilesAct::GoBack, cx);
    }

    pub fn forward(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.act(FilesAct::GoForward, cx);
    }

    pub fn up(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.act(FilesAct::GoUp, cx);
    }

    pub fn open(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.act(FilesAct::OpenSelected, cx);
    }

    pub fn look(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let can_preview = habits(cx).uses_system_panels;
        self.act(FilesAct::QuickLook { can_preview }, cx);
    }

    pub fn new_folder(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.act(FilesAct::NewFolder, cx);
    }

    pub fn move_to(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.act(FilesAct::PickDestination { copies: false }, cx);
    }

    pub fn copy_to(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.act(FilesAct::PickDestination { copies: true }, cx);
    }

    pub fn see_allowed_folders(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        files_look::see_allowed_folders(&self.host, cx);
    }

    pub fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if window.focused_input(cx).is_some() {
            return;
        }
        self.act(FilesAct::Delete, cx);
    }

    pub fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shows_search = true;
        cx.notify();
        self.search
            .update(cx, |search, cx| search.focus(window, cx));
    }

    pub fn rename(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let shown = self.shown(cx);
        if let Some(shown) = shown
            && let [item] = shown.selected_items()[..]
        {
            self.act(FilesAct::Rename(item.path.clone()), cx);
        }
    }

    pub fn copy_path(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let Some(shown) = self.shown(cx) else { return };
        let paths = shown.selected_items().into_iter();
        let paths: Vec<_> = paths.map(|item| item.path.as_str()).collect();
        if !paths.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(paths.join("\n")));
        }
    }

    pub fn download(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let Some(shown) = self.shown(cx).filter(FilesWindow::can_download) else {
            return;
        };
        let paths = shown.selected.into_iter().collect();
        choose_where_to_save(self.host.clone(), paths, cx);
    }

    pub fn upload(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let words = self.words(cx);
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: true,
            multiple: true,
            prompt: Some(words.get(Text::ChooseFilesToUpload).into()),
        });
        let host = self.host.clone();
        cx.spawn(async move |_, cx| {
            if let Ok(Ok(Some(from))) = chosen.await {
                cx.update(|cx| act(&host, FilesAct::Upload { from, into: None }, cx));
            }
        })
        .detach();
    }

    pub fn dropped(&mut self, paths: &ExternalPaths, into: Option<String>, cx: &mut App) {
        self.dropping = None;
        let from: Vec<PathBuf> = paths.paths().to_vec();
        self.act(FilesAct::Upload { from, into }, cx);
    }

    pub fn version_gap(&self, cx: &App) -> Option<VersionGap> {
        let state = self.desktop.read(cx).state();
        state.version_gap(&self.host, NeedsUpdate::Files).cloned()
    }

    pub fn refuses_drop(&mut self, cx: &mut Context<Self>) {
        let told = cx.background_executor().timer(TELLS_WHAT_WAS_DONE);
        self.refused_drop = Some(cx.spawn(async move |this, cx| {
            told.await;
            this.update(cx, |this, cx| {
                this.refused_drop = None;
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    pub fn dragged_over(&mut self, dropping: Option<Dropping>, cx: &mut Context<Self>) {
        if self.dropping != dropping {
            self.dropping = dropping;
            cx.notify();
        }
    }

    pub fn moved(&mut self, moved: &MoveInFiles, _: &mut Window, cx: &mut Context<Self>) {
        let MoveInFiles {
            step,
            extends,
            to_edge,
        } = *moved;
        let select = if to_edge {
            FileSelect::Edge { step, extends }
        } else {
            FileSelect::Step { step, extends }
        };
        self.act(FilesAct::Select(select), cx);
    }

    pub fn open_with_key(&mut self, _: &OpenWithKey, window: &mut Window, cx: &mut Context<Self>) {
        self.open(window, cx);
    }

    pub fn look_with_key(&mut self, _: &LookWithKey, window: &mut Window, cx: &mut Context<Self>) {
        self.look(window, cx);
    }

    pub fn rename_with_key(
        &mut self,
        _: &RenameWithKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.rename(window, cx);
    }

    pub fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.act(FilesAct::Select(FileSelect::All), cx);
    }

    pub fn typed(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let held = keystroke.modifiers;
        let Some(typed) = keystroke.key_char.as_deref().filter(|typed| {
            !(held.platform || held.control || held.alt || held.function)
                && !typed.chars().any(char::is_control)
        }) else {
            return;
        };
        let known = self.typing.take();
        let known = known.filter(|known| known.at.elapsed() < TYPING);
        if known.is_none() && typed == " " {
            return;
        }
        let text = known.map(|known| known.text).unwrap_or_default() + typed;
        self.act(
            FilesAct::Select(FileSelect::Named(Typed::new(text.clone()))),
            cx,
        );
        self.typing = Some(Typing {
            text,
            at: Instant::now(),
        });
        cx.stop_propagation();
    }

    pub fn stop_naming(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let is_composing = self
            .naming
            .as_ref()
            .is_some_and(|naming| naming.input.read(cx).is_composing());
        if event.keystroke.key == "escape" && !is_composing {
            self.act(FilesAct::CancelNaming, cx);
            cx.stop_propagation();
        }
    }
}

pub fn choose_where_to_save(host: HostId, paths: Vec<String>, cx: &mut App) {
    let words = Words(app::desktop(cx).read(cx).state().language);
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some(words.get(Text::ChooseWhereToSave).into()),
    });
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(into))) = chosen.await
            && let Some(into) = into.into_iter().next()
        {
            cx.update(|cx| act(&host, FilesAct::Download { paths, into }, cx));
        }
    })
    .detach();
}

impl gpui_kit::Focusable for FilesWindowView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.list.clone()
    }
}

impl Render for FilesWindowView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_text = window.focused_input(cx).is_some();
        app::show_what_can_be_copied((!has_text).then_some(false), window, cx);
        work_windows::looks_like(&WorkWindow::Files(self.host.clone()), window, cx);
        if !cx.has_active_drag() {
            self.dropping = None;
        }
        let words = self.words(cx);
        match self.shown(cx) {
            Some(shown) => files_look::window(self, &shown, &words, window, cx),
            None => gpui_kit::div().into_any_element(),
        }
    }
}
