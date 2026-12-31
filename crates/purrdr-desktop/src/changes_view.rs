use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Bounds, ClipboardItem, Context, Div, ElementId, Entity, FocusHandle,
    FontWeight, Hsla, Pixels, Role, ScrollHandle, SharedString, Window, div,
};
use purrdr_desktop_core::{
    Action, ChangeKind, ChangedFile, Changes, ChangesTrouble, Desktop, LineCount, PanelPlace,
    State, Step, Text, Token, one_line,
};

use crate::chat_panel_view::section;
use crate::controls::ButtonLook as _;
use crate::keys::{FileDown, FileUp, ShowFile};
use crate::menu::{Choice, Menu, has_context_menu};
use crate::parts::{
    Command, UPDATE, Words, heading, labelled, note, small_note, small_trouble, title_bar_button,
};
use crate::{app, layout, theme};

pub const CONTEXT: &str = "ChangedFiles";

pub struct ChangesView {
    desktop: Entity<Desktop>,
    focus: FocusHandle,
    pointed: Option<String>,
    opened: Option<String>,
    place: PanelPlace,
    scroll: ScrollHandle,
    to_reveal: Rc<RefCell<Option<String>>>,
}

impl ChangesView {
    pub fn new(
        desktop: Entity<Desktop>,
        scroll: ScrollHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&desktop, |this, _, cx| this.changed(cx))
            .detach();
        let focus = cx.focus_handle().tab_stop(true);
        cx.on_focus(&focus, window, |_, _, cx| cx.notify()).detach();
        cx.on_blur(&focus, window, |_, _, cx| cx.notify()).detach();
        Self {
            desktop,
            focus,
            pointed: None,
            opened: None,
            place: PanelPlace::Beside,
            scroll,
            to_reveal: Rc::default(),
        }
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let opened = state.open_diff().map(|opened| opened.file.path.clone());
        if opened != self.opened {
            self.to_reveal.replace(opened.clone());
            self.opened = opened;
        }
        cx.notify();
    }

    pub fn is_put(&mut self, place: PanelPlace) {
        self.place = place;
        self.to_reveal.replace(self.opened.clone());
    }

    fn pointed<'a>(&self, state: &'a State) -> Option<&'a ChangedFile> {
        let files = &state.changes().files;
        let opened = state.open_diff().map(|opened| &opened.file.path);
        let wanted = opened.or(self.pointed.as_ref());
        let pointed = files.iter().find(|file| Some(&file.path) == wanted);
        pointed.or(files.first())
    }

    fn step(&mut self, step: Step, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        if state.open_diff().is_some() {
            return app::apply_later(Action::StepFile(step), cx);
        }
        let files = &state.changes().files;
        let at = self
            .pointed(state)
            .and_then(|pointed| files.iter().position(|file| file == pointed));
        let next = at.and_then(|at| match step {
            Step::Next => (at + 1 < files.len()).then_some(at + 1),
            Step::Previous => at.checked_sub(1),
        });
        if let Some(next) = next {
            self.pointed = Some(files[next].path.clone());
            self.to_reveal.replace(self.pointed.clone());
            cx.notify();
        }
    }

    fn show_pointed(&mut self, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        if let Some(path) = self.pointed(state).map(|file| file.path.clone()) {
            show(path, self.place, cx);
        }
    }

    fn list(&self, state: &State, words: &Words, window: &Window, cx: &mut Context<Self>) -> Div {
        let changes = state.changes();
        let has_keyboard = self.focus.is_focused(window);
        let pointed = self.pointed(state).filter(|_| has_keyboard);
        let opened = state.open_diff().map(|opened| &opened.file.path);
        let is_in_front = has_keyboard && window.is_window_active();
        let rows = changes.files.iter().map(|file| {
            let look = RowLook {
                is_open: opened == Some(&file.path),
                is_in_front,
                is_pointed: pointed == Some(file) && window.last_input_was_keyboard(),
                comments: state.review().count_in(&file.path),
            };
            row(file, look, self.place, words, cx)
        });
        let rows: Vec<_> = rows.collect();
        let paths = changes.files.iter().map(|file| file.path.clone());
        let paths: Vec<_> = paths.collect();
        let (to_reveal, scroll) = (self.to_reveal.clone(), self.scroll.clone());
        let list = v_flex()
            .on_children_prepainted(move |rows, window, cx| {
                let wanted = to_reveal.take();
                let place = paths.iter().position(|path| Some(path) == wanted.as_ref());
                let row = place.and_then(|place| rows.get(place));
                if row.is_some_and(|row| reveal(row, &scroll)) {
                    window.defer(cx, |window, _| window.refresh());
                }
            })
            .id("changed-files")
            .role(Role::ListBox)
            .aria_label(words.get(Text::ChangedFiles))
            .test_support()
            .track_focus(&self.focus)
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &FileUp, _, cx| this.step(Step::Previous, cx)))
            .on_action(cx.listener(|this, _: &FileDown, _, cx| this.step(Step::Next, cx)))
            .on_action(cx.listener(|this, _: &ShowFile, _, cx| this.show_pointed(cx)))
            .gap(layout::BARELY)
            .children(rows);
        let quiet = cx.theme().muted_foreground;
        let count = words.files(changes.files.len());
        let place = changes.branch.iter().cloned().chain([count]);
        let place = place.collect::<Vec<_>>().join(" · ");
        let place = SharedString::from(one_line(&place));
        let branch = labelled("branch", Role::Label, place.clone())
            .flex()
            .items_center()
            .gap(layout::TAG_GAP)
            .text_size(layout::PANEL_TEXT)
            .child(
                Icon::new(MoreIcons::GitBranch)
                    .size(layout::TROUBLE_MARK)
                    .flex_none()
                    .text_color(quiet),
            )
            .child(div().min_w_0().truncate().child(place));
        v_flex()
            .gap(layout::GAP)
            .children(changes.trouble.map(|trouble| {
                let mut said = vec![words.get(title(trouble)), words.get(told(trouble))];
                said.dedup();
                let said = said.join(" · ");
                small_trouble(&said, cx)
            }))
            .child(branch)
            .child(list)
            .children(
                changes
                    .is_incomplete
                    .then(|| small_note(words.get(Text::ChangesIncomplete), cx)),
            )
    }
}

impl Render for ChangesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state().clone();
        let words = Words(state.language);
        let changes = state.changes();
        let reload = if changes.is_reading {
            div()
                .px(layout::TAG_GAP)
                .child(Spinner::new().small())
                .into_any_element()
        } else {
            title_bar_button(
                "reload-changes",
                MoreIcons::RefreshCw,
                words.get(Text::ReloadChanges),
                cx,
            )
            .small()
            .disabled(!state.can_reload_changes())
            .tooltip(words.get(Text::ReloadChanges))
            .on_click(|_, _, cx| app::apply_later(Action::ReloadChanges, cx))
            .into_any_element()
        };
        let body = if changes.files.is_empty() {
            let host = state.chat_behind().map(|chat| chat.host.as_str());
            nothing(changes, host.unwrap_or_default(), &words, cx)
        } else {
            self.list(&state, &words, window, cx)
        };
        section(words.get(Text::Changes), Some(reload), body, cx)
    }
}

fn reveal(row: &Bounds<Pixels>, scroll: &ScrollHandle) -> bool {
    let shown = scroll.bounds();
    let mut offset = scroll.offset();
    if row.top() < shown.top() {
        offset.y += shown.top() - row.top();
    } else if row.bottom() > shown.bottom() {
        offset.y -= row.bottom() - shown.bottom();
    } else {
        return false;
    }
    scroll.set_offset(offset);
    true
}

fn show(path: String, place: PanelPlace, cx: &mut App) {
    cx.defer(move |cx| {
        app::apply(Action::OpenDiff(path), cx);
        if place == PanelPlace::Over {
            app::apply(Action::PutChatPanelAway, cx);
        }
    });
}

fn title(trouble: ChangesTrouble) -> Text {
    match trouble {
        ChangesTrouble::HostTooOld => Text::UpdateToSeeChanges,
        ChangesTrouble::NotGit => Text::NotGitFolder,
        ChangesTrouble::MovedFolder => Text::AgentMovedFolder,
        ChangesTrouble::FolderUnknown
        | ChangesTrouble::ChatChanged
        | ChangesTrouble::LineLost
        | ChangesTrouble::Failed => Text::ChangesUnreadable,
    }
}

pub fn told(trouble: ChangesTrouble) -> Text {
    match trouble {
        ChangesTrouble::HostTooOld => Text::UpdateToSeeChanges,
        ChangesTrouble::NotGit => Text::NotGitFolderTold,
        ChangesTrouble::MovedFolder => Text::AgentMovedFolderTold,
        ChangesTrouble::FolderUnknown => Text::ChangesFolderUnknown,
        ChangesTrouble::ChatChanged => Text::ChangesChatChanged,
        ChangesTrouble::LineLost => Text::ChangesLineLost,
        ChangesTrouble::Failed => Text::ChangesFailed,
    }
}

fn nothing(changes: &Changes, host: &str, words: &Words, cx: &App) -> Div {
    let quiet = cx.theme().muted_foreground;
    let Some(trouble) = changes.trouble else {
        if changes.read_at.is_none() {
            let loading = h_flex()
                .gap(layout::GAP)
                .child(Spinner::new().small())
                .child(note(words.get(Text::LoadingChanges), cx));
            return empty().child(loading);
        }
        let branch = changes.branch.as_deref().map(one_line);
        return empty()
            .child(mark(IconName::Check, quiet))
            .child(heading(words.get(Text::NoChanges), layout::PANEL_TEXT))
            .children(branch.map(|branch| small_note(&branch, cx)));
    };
    let told = match trouble {
        ChangesTrouble::HostTooOld => words.about(Text::RunOnNamedHost, host),
        _ => words.get(told(trouble)).to_owned(),
    };
    let (icon, color) = match trouble {
        ChangesTrouble::HostTooOld => (Icon::new(IconName::Info), quiet),
        ChangesTrouble::NotGit | ChangesTrouble::MovedFolder => {
            (Icon::new(MoreIcons::GitBranch), quiet)
        }
        _ => (Icon::new(IconName::TriangleAlert), cx.theme().danger),
    };
    let again = match trouble {
        ChangesTrouble::HostTooOld | ChangesTrouble::NotGit => None,
        ChangesTrouble::MovedFolder => Some(Text::ReloadShort),
        _ => Some(Text::TryAgain),
    };
    empty()
        .child(mark(icon, color))
        .child(heading(words.get(title(trouble)), layout::PANEL_TEXT))
        .child(small_note(&told, cx))
        .when(trouble == ChangesTrouble::HostTooOld, |empty| {
            empty.child(Command::new("update-for-changes", UPDATE, words))
        })
        .children(again.map(|again| read_again("read-changes-again", again, words, cx)))
}

pub fn read_again(id: &'static str, name: Text, words: &Words, cx: &App) -> Button {
    Button::new(id)
        .plain(cx)
        .label(words.get(name))
        .on_click(|_, _, cx| app::apply_later(Action::ReloadChanges, cx))
}

fn mark(icon: impl Into<Icon>, color: Hsla) -> Icon {
    icon.into().size(layout::STEP_SIZE).text_color(color)
}

fn empty() -> Div {
    v_flex()
        .w_full()
        .items_center()
        .text_center()
        .gap(layout::GAP)
        .py(layout::WIDE_GAP)
}

#[derive(Clone, Copy)]
struct RowLook {
    is_open: bool,
    is_in_front: bool,
    is_pointed: bool,
    comments: usize,
}

fn row(
    file: &ChangedFile,
    look: RowLook,
    place: PanelPlace,
    words: &Words,
    cx: &App,
) -> AnyElement {
    let is_filled = look.is_open && look.is_in_front;
    let (text, quiet) = if is_filled {
        let on_fill = theme::color(Token::OnFill, cx);
        (on_fill, on_fill)
    } else {
        (cx.theme().foreground, cx.theme().muted_foreground)
    };
    let name = SharedString::from(one_line(file.name()));
    let told = kind_and_folder(file, words);
    let lines = file.lines.map(short_count);
    let comments = (look.comments > 0).then(|| words.comments(look.comments));
    let label = [
        Some(name.to_string()),
        Some(told.clone()),
        lines.clone(),
        comments.clone(),
    ];
    let label = label.into_iter().flatten().collect::<Vec<_>>().join(", ");
    let path = file.path.clone();
    let letter = div()
        .flex_none()
        .size(layout::KIND_MARK)
        .rounded(layout::TAG_RADIUS)
        .bg(theme::color(Token::SurfaceInset, cx))
        .when(is_filled, |letter| {
            letter.bg(text.opacity(layout::KIND_MARK_ON_FILL))
        })
        .flex()
        .items_center()
        .justify_center()
        .font_family(cx.theme().mono_font_family.clone())
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(layout::SMALL_TEXT)
        .child(kind_letter(&file.kind));
    let shown = h_flex()
        .id(ElementId::Name(format!("changed-{}", file.path).into()))
        .role(Role::ListBoxOption)
        .aria_label(label)
        .aria_selected(look.is_open)
        .test_support()
        .gap(layout::GAP)
        .mx(-layout::GAP)
        .px(layout::GAP)
        .py(layout::FILE_ROW_TOP)
        .rounded(layout::CONTROL_RADIUS)
        .border_2()
        .border_color(if look.is_pointed {
            theme::color(Token::AccentText, cx)
        } else {
            gpui_kit::transparent_black()
        })
        .text_color(text)
        .when(look.is_open, |row| {
            let fill = match is_filled {
                true => Token::SelectedFill,
                false => Token::SurfaceSelected,
            };
            row.bg(theme::color(fill, cx))
        })
        .child(letter)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .text_size(layout::PANEL_TEXT)
                        .when(look.is_open && !is_filled, |name| {
                            name.font_weight(FontWeight::SEMIBOLD)
                        })
                        .child(name),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(layout::SMALL_TEXT)
                        .text_color(quiet)
                        .child(told),
                ),
        )
        .children(comments.map(|_| {
            h_flex()
                .flex_none()
                .gap(layout::TIGHT_GAP)
                .text_size(layout::SMALL_TEXT)
                .text_color(quiet)
                .child(Icon::new(MoreIcons::MessageSquare).size(layout::TROUBLE_MARK))
                .child(look.comments.to_string())
        }))
        .children(lines.map(|lines| {
            div()
                .flex_none()
                .text_size(layout::SMALL_TEXT)
                .text_color(quiet)
                .child(lines)
        }))
        .on_click(move |_, _, cx| show(path.clone(), place, cx));
    let (path, name) = (file.path.clone(), file.name().to_owned());
    let names = [Text::ShowDiff, Text::CopyFileName, Text::CopyPath];
    let names = names.map(|name| SharedString::from(words.copying(name, cx)));
    let menu = move |_: &mut Window, _: &mut App| {
        let (opened, path, name) = (path.clone(), path.clone(), name.clone());
        Menu::new()
            .choice(
                Choice::new(names[0].clone())
                    .on_choose(move |_, cx| show(opened.clone(), place, cx)),
            )
            .separator()
            .choice(Choice::new(names[1].clone()).on_choose(move |_, cx| copy(&name, cx)))
            .choice(Choice::new(names[2].clone()).on_choose(move |_, cx| copy(&path, cx)))
    };
    has_context_menu(shown, menu, cx)
}

fn copy(text: &str, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
}

fn short_count(lines: LineCount) -> String {
    format!("+{} −{}", lines.added, lines.deleted)
}

fn kind_letter(kind: &ChangeKind) -> &'static str {
    match kind {
        ChangeKind::Added => "A",
        ChangeKind::Untracked => "U",
        ChangeKind::Modified => "M",
        ChangeKind::Deleted => "D",
        ChangeKind::Renamed { .. } => "R",
        ChangeKind::Unrecognized => "?",
    }
}

fn kind_name(kind: &ChangeKind) -> Text {
    match kind {
        ChangeKind::Added => Text::FileAdded,
        ChangeKind::Untracked => Text::FileUntracked,
        ChangeKind::Modified => Text::FileModified,
        ChangeKind::Deleted => Text::FileDeleted,
        ChangeKind::Renamed { .. } => Text::FileRenamed,
        ChangeKind::Unrecognized => Text::FileChanged,
    }
}

fn kind_and_folder(file: &ChangedFile, words: &Words) -> String {
    if let ChangeKind::Renamed { from } = &file.kind {
        let from = from.rsplit('/').next().unwrap_or(from);
        return words.about(Text::FileRenamedFrom, &one_line(from));
    }
    let kind = words.get(kind_name(&file.kind)).to_owned();
    let folder = file.folder().map(one_line);
    [Some(kind), folder]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
}

pub fn told_of(file: &ChangedFile, words: &Words) -> String {
    let lines = file.lines.and_then(|lines| long_count(lines, words));
    [Some(kind_and_folder(file, words)), lines]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
}

fn long_count(lines: LineCount, words: &Words) -> Option<String> {
    let LineCount { added, deleted } = lines;
    let text = match (added, deleted) {
        (0, 0) => return None,
        (1, 0) => Text::OneLineAdded,
        (_, 0) => return Some(words.counted(Text::LinesAdded, added)),
        (0, 1) => Text::OneLineDeleted,
        (0, _) => return Some(words.counted(Text::LinesDeleted, deleted)),
        (1, _) => Text::OneLineAddedAndDeleted,
        _ => Text::LinesAddedAndDeleted,
    };
    let told = words.get(text).replace("{added}", &added.to_string());
    Some(told.replace("{deleted}", &deleted.to_string()))
}
