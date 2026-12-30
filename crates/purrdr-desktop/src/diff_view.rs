use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, FocusHandle, FontWeight, ListAlignment, ListState, Role,
    SharedString, Window, div, list,
};
use jiff::ZonedDateTime;
use purrdr_desktop_core::{
    Action, ChangeKind, ChangedFile, Desktop, Diff, DiffRow, LineKind, OpenDiff, ShownLine, State,
    Step, Text, Token, one_line, told_moment,
};

use crate::changes_view::{read_again, told, told_of};
use crate::controls::tool_group;
use crate::keys::{LeavePage, LineDown, LineUp, PageDown, PageUp};
use crate::parts::{Words, explained, heading, note, title_bar_button};
use crate::system::habits;
use crate::{app, layout, theme};

pub const CONTEXT: &str = "Diff";

pub struct DiffView {
    desktop: Entity<Desktop>,
    focus: FocusHandle,
    list: ListState,
    shown: Option<OpenDiff>,
    line: Option<usize>,
}

impl DiffView {
    pub fn new(desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&desktop, |this, _, cx| {
            this.follow(cx);
            cx.notify();
        })
        .detach();
        let focus = cx.focus_handle().tab_stop(true);
        cx.on_focus(&focus, window, |_, _, cx| cx.notify()).detach();
        cx.on_blur(&focus, window, |_, _, cx| cx.notify()).detach();
        Self {
            desktop,
            focus,
            list: ListState::new(0, ListAlignment::Top, layout::DRAWN_AHEAD),
            shown: None,
            line: None,
        }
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
            self.list.reset(self.rows().len());
            self.line = at;
        } else if was.and_then(|was| was.at) != at {
            self.line = at;
        } else {
            return;
        }
        if let Some(at) = at {
            self.list.scroll_to_reveal_item(at);
        }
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
            self.line = Some(next);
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
            Some(DiffRow::Line(line)) => self::line(line, index, is_pointed, &words, cx),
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
                        let from = from.rsplit('/').next().unwrap_or(from);
                        let told = words.get(Text::RenamedFromTo);
                        told.replace("{from}", &one_line(from))
                            .replace("{to}", &one_line(file.name()))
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
            other => {
                let (icon, title, told) = match other {
                    Diff::Binary => (MoreIcons::Image, Text::BinaryFile, Text::BinaryFileTold),
                    Diff::TooLarge => (MoreIcons::File, Text::DiffTooLarge, Text::DiffTooLargeTold),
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
        if !shown.has_changed_since {
            return None;
        }
        let read_at = shown.read_at?;
        let read_at = told_moment(read_at, &ZonedDateTime::now(), words.0);
        let notice = explained(
            IconName::TriangleAlert,
            theme::color(Token::StatusNeedsYou, cx),
            words.get(Text::FileChangedAgain),
            &words.about(Text::DiffFrom, &read_at),
            Some(read_again("show-newest-diff", Text::ReloadShort, words, cx)),
            cx,
        );
        Some(div().flex_none().p(layout::WIDE_GAP).child(notice))
    }
}

impl Render for DiffView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let words = Words(self.desktop.read(cx).state().language);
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
            .children(self.content(&words, cx))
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

fn marked(row: Div, kind: LineKind) -> Div {
    row.when(kind == LineKind::Added, |row| {
        row.font_weight(FontWeight::SEMIBOLD)
    })
}

fn line(shown: &ShownLine, index: usize, is_pointed: bool, words: &Words, cx: &App) -> AnyElement {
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
        .relative()
        .w_full()
        .child(marked(body, shown.kind))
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
