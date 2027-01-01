use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, FocusHandle, FontWeight, ListAlignment, ListOffset,
    ListState, Role, SharedString, Window, div, list,
};
use jiff::ZonedDateTime;
use purrdr_desktop_core::{
    Action, ChangeKind, ChangedFile, Desktop, Diff, DiffRow, EditingComment, LineCount, LineKind,
    OpenDiff, Review, ReviewAct, ShownLine, State, Step, Text, Token, one_line, told_file_size,
    told_moment,
};

use crate::changes_view::{read_again, told, told_of};
use crate::comment_view::{CommentEditor, act, being_written, kept};
use crate::controls::tool_group;
use crate::keys::{LeavePage, LineDown, LineUp, PageDown, PageUp};
use crate::parts::{Words, explained, heading, note, title_bar_button};
use crate::review_view::review_foot;
use crate::system::habits;
use crate::{app, layout, theme};

pub const CONTEXT: &str = "Diff";

pub struct DiffView {
    desktop: Entity<Desktop>,
    focus: FocusHandle,
    list: ListState,
    shown: Option<OpenDiff>,
    line: Option<usize>,
    editor: Entity<CommentEditor>,
    review: Review,
}

impl DiffView {
    pub fn new(desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&desktop, |this, _, cx| {
            this.follow(cx);
            this.follow_review(cx);
            cx.notify();
        })
        .detach();
        let focus = cx.focus_handle().tab_stop(true);
        cx.on_focus(&focus, window, |_, _, cx| cx.notify()).detach();
        cx.on_blur(&focus, window, |_, _, cx| cx.notify()).detach();
        let editor = cx.new(|cx| CommentEditor::new(desktop.clone(), focus.clone(), window, cx));
        Self {
            desktop,
            focus,
            list: ListState::new(0, ListAlignment::Top, layout::DRAWN_AHEAD),
            shown: None,
            line: None,
            editor,
            review: Review::default(),
        }
    }

    pub fn editor(&self) -> Entity<CommentEditor> {
        self.editor.clone()
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }

    pub fn has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    fn rows(&self) -> &[DiffRow] {
        self.shown.as_ref().map_or(&[], |shown| shown.diff.rows())
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        let now = self.desktop.read(cx).state().open_diff().cloned();
        let was = std::mem::replace(&mut self.shown, now);
        let at = self.shown.as_ref().and_then(|now| now.at);
        let same =
            |was: &OpenDiff, now: &OpenDiff| was.file.path == now.file.path && was.diff == now.diff;
        let is_same = was
            .as_ref()
            .zip(self.shown.as_ref())
            .is_some_and(|(was, now)| same(was, now));
        if !is_same {
            let kept = was.as_ref().and_then(|was| self.same_scroll(was));
            self.list.reset(self.rows().len());
            self.line = at;
            if let Some(kept) = kept {
                self.list.scroll_to(kept);
                return;
            }
        } else if was.and_then(|was| was.at) != at {
            self.line = at;
        } else {
            return;
        }
        if let Some(at) = at {
            self.list.scroll_to_reveal_item(at);
        }
    }

    fn same_scroll(&self, was: &OpenDiff) -> Option<ListOffset> {
        let now = self.shown.as_ref()?;
        if now.file.path != was.file.path {
            return None;
        }
        let top = self.list.logical_scroll_top();
        let item_ix = now.diff.same_place(&was.diff, top.item_ix)?;
        Some(ListOffset { item_ix, ..top })
    }

    fn follow_review(&mut self, cx: &mut Context<Self>) {
        let now = self.desktop.read(cx).state().review().clone();
        let was = std::mem::replace(&mut self.review, now);
        if was == self.review {
            return;
        }
        let places = |review: &Review| {
            let kept = review.here.iter().filter_map(|(_, row)| *row);
            let written = review.editing.as_ref().and_then(|editing| editing.at);
            kept.chain(written).collect::<Vec<_>>()
        };
        for row in places(&was).into_iter().chain(places(&self.review)) {
            if row < self.list.item_count() {
                self.list.remeasure_items(row..row + 1);
            }
        }
        let place = |review: &Review| {
            let editing = review.editing.as_ref()?;
            editing.at.map(|at| (at, editing.id))
        };
        if let Some((at, _)) = place(&self.review).filter(|now| place(&was) != Some(*now)) {
            self.list.scroll_to_reveal_item(at);
            self.point_at(at, cx);
        }
    }

    fn point_at(&mut self, row: usize, cx: &mut Context<Self>) {
        self.line = Some(row);
        app::apply_later(Action::PointAtRow(row), cx);
    }

    pub fn comment_here(&mut self, cx: &mut Context<Self>) {
        let is_line = |row: &DiffRow| matches!(row, DiffRow::Line(_));
        let first = || self.rows().iter().position(is_line);
        if let Some(line) = self.line.or_else(first) {
            act(ReviewAct::StartAt(line), cx);
        }
    }

    fn written_at(&self, row: Option<usize>) -> Option<&EditingComment> {
        let editing = self.review.editing.as_ref()?;
        let path = &self.shown.as_ref()?.file.path;
        let is_here = editing.path == *path && editing.at == row && !self.review.is_listed;
        is_here.then_some(editing)
    }

    fn comments_at(&self, row: Option<usize>, words: &Words, cx: &App) -> Vec<Div> {
        let editing = self.review.editing.as_ref();
        let edited = editing.filter(|_| !self.review.is_listed);
        let edited = edited.and_then(|editing| editing.id);
        let here = self.review.here.iter();
        let here = here.filter(|(id, at)| *at == row && Some(*id) != edited);
        let comments = here.filter_map(|(id, _)| {
            let mut comments = self.review.comments.iter();
            comments.find(|comment| comment.id == *id)
        });
        let shown = comments.map(|comment| kept(comment, self.review.may_write(), words, cx));
        let written = self.written_at(row);
        let written = written.map(|editing| being_written(editing, &self.editor, words, cx));
        shown.chain(written).collect()
    }

    fn astray(&self, words: &Words, cx: &App) -> Option<impl IntoElement + use<>> {
        let comments = self.comments_at(None, words, cx);
        (!comments.is_empty()).then(|| {
            v_flex()
                .id("comments-astray")
                .flex_none()
                .w_full()
                .max_h(layout::COMMENTS_ASTRAY_HEIGHT)
                .overflow_y_scroll()
                .children(comments.into_iter().map(Styled::flex_none))
        })
    }

    fn step(&mut self, step: Step, cx: &mut Context<Self>) {
        let rows = self.rows();
        let is_line = |index: &usize| matches!(rows[*index], DiffRow::Line(_));
        let next = match (self.line, step) {
            (None, _) => (0..rows.len()).find(is_line),
            (Some(at), Step::Next) => (at + 1..rows.len()).find(is_line),
            (Some(at), Step::Previous) => (0..at).rev().find(is_line),
        };
        if let Some(next) = next {
            self.point_at(next, cx);
            self.list.scroll_to_reveal_item(next);
            cx.notify();
        }
    }

    fn turn_page(&mut self, pages: f32, cx: &mut Context<Self>) {
        let page = self.list.viewport_bounds().size.height - layout::PAGE_OVERLAP;
        self.list.scroll_by(page * pages);
        cx.notify();
    }

    fn row(&mut self, index: usize, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let words = Words(self.desktop.read(cx).state().language);
        let is_pointed = self.line == Some(index)
            && self.focus.is_focused(window)
            && window.last_input_was_keyboard();
        match self.rows().get(index) {
            Some(DiffRow::Section { before, after }) => section(*before, *after, cx),
            Some(DiffRow::Line(line)) => {
                let add = self
                    .review
                    .may_write()
                    .then(|| add_comment(index, is_pointed, &words, cx));
                v_flex()
                    .w_full()
                    .child(self::line(line, index, is_pointed, add, &words, cx))
                    .children(self.comments_at(Some(index), &words, cx))
                    .into_any_element()
            }
            None => div().into_any_element(),
        }
    }

    fn table(&self, words: &Words, cx: &mut Context<Self>) -> Div {
        let rows = list(
            self.list.clone(),
            cx.processor(|this, index, window, cx| this.row(index, window, cx)),
        );
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(
                div()
                    .id("diff-rows")
                    .role(Role::Table)
                    .aria_label(words.get(Text::Diff))
                    .test_support()
                    .size_full()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_size(layout::PANEL_TEXT)
                    .line_height(layout::DIFF_LINE)
                    .child(rows.size_full()),
            )
            .vertical_scrollbar(&self.list)
    }

    fn content(&self, words: &Words, cx: &mut Context<Self>) -> Option<Div> {
        let shown = self.shown.as_ref()?;
        let file = &shown.file;
        let quiet = cx.theme().muted_foreground;
        let (icon, color, title, told) = match &shown.diff {
            Diff::Rows(_) => return Some(self.table(words, cx)),
            Diff::Reading => {
                let loading = h_flex()
                    .gap(layout::GAP)
                    .child(Spinner::new().small())
                    .child(note(words.get(Text::LoadingDiff), cx));
                return Some(middle().child(loading));
            }
            Diff::Unchanged => {
                let told = match &file.kind {
                    ChangeKind::Renamed { from } => {
                        let (from, to) = match file.old_name() {
                            Some(name) => (name, file.name()),
                            None => (from.as_str(), file.path.as_str()),
                        };
                        let told = words.get(Text::RenamedFromTo);
                        told.replace("{from}", &one_line(from))
                            .replace("{to}", &one_line(to))
                    }
                    _ => words.get(Text::NoTextChangesTold).to_owned(),
                };
                (Icon::new(MoreIcons::File), quiet, Text::NoTextChanges, told)
            }
            Diff::Failed(trouble) => (
                Icon::new(IconName::TriangleAlert),
                cx.theme().danger,
                Text::DiffNotLoaded,
                words.get(told(*trouble)).to_owned(),
            ),
            Diff::TooLarge { lines, size } => (
                Icon::new(MoreIcons::File),
                quiet,
                Text::DiffTooLarge,
                too_large(*lines, *size, words),
            ),
            other => {
                let (icon, title, told) = match other {
                    Diff::Binary => (MoreIcons::Image, Text::BinaryFile, Text::BinaryFileTold),
                    Diff::Withheld => (
                        MoreIcons::KeyRound,
                        Text::FileWithheld,
                        Text::FileWithheldTold,
                    ),
                    Diff::Gone => (
                        MoreIcons::File,
                        Text::FileNoLongerChanged,
                        Text::FileNoLongerChangedTold,
                    ),
                    _ => (
                        MoreIcons::File,
                        Text::DiffUnreadable,
                        Text::DiffUnreadableTold,
                    ),
                };
                (Icon::new(icon), quiet, title, words.get(told).to_owned())
            }
        };
        let again = matches!(shown.diff, Diff::Failed(_));
        let again = again.then(|| read_again("read-diff-again", Text::TryAgain, words, cx));
        let page = middle()
            .child(icon.size(layout::STEP_SIZE).text_color(color))
            .child(heading(words.get(title), layout::BODY_TEXT))
            .child(note(&told, cx))
            .children(again);
        Some(page)
    }

    fn changed_since(&self, words: &Words, cx: &App) -> Option<Div> {
        let shown = self.shown.as_ref()?;
        let title = match (shown.trouble, shown.has_changed_since) {
            (Some(_), _) => Text::DiffNotNewest,
            (None, true) => Text::FileChangedAgain,
            (None, false) => return None,
        };
        let read_at = shown.read_at?;
        let read_at = told_moment(read_at, &ZonedDateTime::now(), words.0);
        let notice = explained(
            IconName::TriangleAlert,
            theme::color(Token::StatusNeedsYou, cx),
            words.get(title),
            &words.about(Text::DiffFrom, &read_at),
            Some(read_again("show-newest-diff", Text::ReloadShort, words, cx)),
            cx,
        );
        Some(div().flex_none().p(layout::WIDE_GAP).child(notice))
    }
}

impl Render for DiffView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let width = window.viewport_size().width.as_f32();
        let has_panel = state.panel(width).is_some();
        let foot = (!has_panel).then(|| review_foot(state, &words, cx));
        v_flex()
            .id("diff")
            .test_support()
            .size_full()
            .track_focus(&self.focus)
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &LineUp, _, cx| this.step(Step::Previous, cx)))
            .on_action(cx.listener(|this, _: &LineDown, _, cx| this.step(Step::Next, cx)))
            .on_action(cx.listener(|this, _: &PageUp, _, cx| this.turn_page(-1., cx)))
            .on_action(cx.listener(|this, _: &PageDown, _, cx| this.turn_page(1., cx)))
            .on_action(|_: &LeavePage, _, cx| app::apply_later(Action::LeavePage, cx))
            .bg(cx.theme().background)
            .pt(habits(cx).title_bar_height)
            .child(
                div()
                    .flex_none()
                    .w_full()
                    .border_t_1()
                    .border_color(cx.theme().border),
            )
            .children(self.changed_since(&words, cx))
            .children(self.astray(&words, cx))
            .children(self.content(&words, cx))
            .children(foot.flatten())
    }
}

fn middle() -> Div {
    v_flex()
        .flex_1()
        .min_h_0()
        .w_full()
        .items_center()
        .justify_center()
        .text_center()
        .gap(layout::GAP)
        .px(layout::PAGE_INSET)
}

fn section(before: (u32, usize), after: (u32, usize), cx: &App) -> AnyElement {
    let side = |(first, count): (u32, usize)| format!("{first},{count}");
    div()
        .w_full()
        .pl(layout::DIFF_SECTION_INSET)
        .pr(layout::CARD_INSET)
        .py(layout::FILE_ROW_TOP)
        .bg(theme::color(Token::SurfaceRaised, cx))
        .text_size(layout::SMALL_TEXT)
        .text_color(cx.theme().muted_foreground)
        .child(format!("@@ −{} +{} @@", side(before), side(after)))
        .into_any_element()
}

fn marked(row: Div, kind: LineKind, cx: &App) -> Div {
    match kind {
        LineKind::Same => row,
        LineKind::Added => row.bg(theme::color(Token::DiffAddedWash, cx)),
        LineKind::Deleted => row.bg(theme::color(Token::DiffRemovedWash, cx)),
    }
}

fn add_comment(index: usize, is_pointed: bool, words: &Words, cx: &App) -> AnyElement {
    let label = words.get(Text::CommentOnThisLine);
    div()
        .id(("comment-on", index))
        .role(Role::Button)
        .aria_label(label)
        .tooltip(move |window, cx| Tooltip::new(label).build(window, cx))
        .test_support()
        .absolute()
        .left(layout::TAG_GAP)
        .top_0()
        .size(layout::ADD_COMMENT)
        .flex()
        .items_center()
        .justify_center()
        .rounded(layout::TAG_RADIUS)
        .bg(cx.theme().primary)
        .text_color(cx.theme().primary_foreground)
        .cursor_pointer()
        .when(!is_pointed, |button| {
            button
                .opacity(0.)
                .group_hover("diff-line", |button| button.opacity(1.))
        })
        .child(Icon::new(IconName::Plus).xsmall())
        .on_click(move |_, _, cx| act(ReviewAct::StartAt(index), cx))
        .into_any_element()
}

fn line(
    shown: &ShownLine,
    index: usize,
    is_pointed: bool,
    add: Option<AnyElement>,
    words: &Words,
    cx: &App,
) -> AnyElement {
    let (sign, kind) = match shown.kind {
        LineKind::Same => ("", Text::LineUnchanged),
        LineKind::Added => ("+", Text::LineAdded),
        LineKind::Deleted => ("−", Text::LineDeleted),
    };
    let quiet = cx.theme().muted_foreground;
    let number = |number: Option<u32>| {
        div()
            .flex_none()
            .w(layout::DIFF_NUMBER)
            .text_right()
            .text_color(quiet)
            .children(number.map(|number| number.to_string()))
    };
    let numbered = words.counted(Text::LineNumbered, shown.number().unwrap_or_default());
    let label = [numbered.as_str(), words.get(kind), shown.text.trim()];
    let label = label.into_iter().filter(|part| !part.is_empty());
    let label = label.collect::<Vec<_>>().join(", ");
    let body = h_flex()
        .w_full()
        .items_start()
        .gap(layout::GAP)
        .pr(layout::CARD_INSET)
        .child(number(shown.before))
        .child(number(shown.after))
        .child(
            div()
                .flex_none()
                .w(layout::DIFF_SIGN)
                .font_weight(FontWeight::BOLD)
                .child(sign),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .min_h(layout::DIFF_LINE)
                .child(SharedString::from(shown.text.clone())),
        );
    div()
        .id(("diff-line", index))
        .role(Role::Row)
        .aria_label(label)
        .aria_selected(is_pointed)
        .test_support()
        .group("diff-line")
        .relative()
        .w_full()
        .child(marked(body, shown.kind, cx))
        .children(add)
        .when(is_pointed, |row| {
            let ring = div().absolute().inset_0().border_2();
            row.child(ring.border_color(theme::color(Token::AccentText, cx)))
        })
        .into_any_element()
}

pub fn back(words: &Words, cx: &App) -> Div {
    let label = words.get(Text::BackToChat);
    let button = title_bar_button("leave-page", IconName::ChevronLeft, label, cx)
        .tooltip(label)
        .on_click(|_, _, cx| app::apply_later(Action::LeavePage, cx));
    tool_group([button], cx)
}

pub fn title(file: &ChangedFile, words: &Words) -> (String, String) {
    (one_line(file.name()), told_of(file, words))
}

pub fn steps(state: &State, words: &Words, cx: &App) -> Option<Div> {
    let shown = state.open_diff()?;
    let button = |id, icon, name, step, is_usable: bool| -> Button {
        let label = words.get(name);
        title_bar_button(id, icon, label, cx)
            .disabled(!is_usable)
            .tooltip(label)
            .on_click(move |_, _, cx| app::apply_later(Action::StepFile(step), cx))
    };
    let previous = button(
        "previous-file",
        IconName::ChevronUp,
        Text::PreviousFile,
        Step::Previous,
        shown.has_previous,
    );
    let next = button(
        "next-file",
        IconName::ChevronDown,
        Text::NextFile,
        Step::Next,
        shown.has_next,
    );
    Some(tool_group([previous, next], cx))
}

fn too_large(lines: Option<LineCount>, size: Option<u64>, words: &Words) -> String {
    let told = match (lines, size) {
        (Some(lines), _) => words
            .get(Text::DiffTooLargeLines)
            .replace("{added}", &lines.added.to_string())
            .replace("{deleted}", &lines.deleted.to_string()),
        (None, Some(_)) => words.get(Text::DiffTooLargeSize).to_owned(),
        (None, None) => words.get(Text::DiffTooLargeTold).to_owned(),
    };
    match size {
        Some(size) => {
            let size = words
                .get(Text::ChangedFileSize)
                .replace("{size}", &told_file_size(size));
            words.one_after_another(&size, &told)
        }
        None => told,
    }
}
