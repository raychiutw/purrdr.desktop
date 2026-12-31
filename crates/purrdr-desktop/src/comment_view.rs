use std::sync::Arc;

use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Div, Entity, EntityInputHandler as _, FocusHandle, KeyContext, SharedString,
    Window, div,
};
use purrdr_desktop_core::{
    Action, ChatKey, Comment, CommentId, Desktop, EditingComment, LineIssue, ReviewAct, ShownLine,
    State, Text, Token, Typed,
};

use crate::controls::ButtonLook as _;
use crate::keys::{CancelComment, KeepComposing};
use crate::parts::{Words, heading, paragraph, small_note, title_bar_button};
use crate::system::habits;
use crate::{app, layout, platform_ime, theme};

pub const CONTEXT: &str = "ReviewComment";

const LEAST_LINES: usize = 2;
const MOST_LINES: usize = 8;

#[derive(PartialEq)]
struct Which {
    chat: Option<ChatKey>,
    id: Option<CommentId>,
    path: String,
    line: ShownLine,
}

pub struct CommentEditor {
    desktop: Entity<Desktop>,
    input: Entity<TextareaState>,
    which: Option<Which>,
    text: Arc<str>,
    beside: FocusHandle,
    listed: FocusHandle,
}

pub fn act(act: ReviewAct, cx: &mut App) {
    app::apply_later(Action::OnReview(act), cx);
}

impl CommentEditor {
    pub fn new(
        desktop: Entity<Desktop>,
        beside: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| TextareaState::new(window, cx).auto_grow(LEAST_LINES, MOST_LINES));
        cx.subscribe(&input, |_, _, event, cx| {
            if let InputEvent::PressEnter {
                secondary: true, ..
            } = event
            {
                act(ReviewAct::Save, cx);
            }
        })
        .detach();
        cx.observe(&input, Self::typed).detach();
        cx.observe_in(&desktop, window, |this, _, window, cx| {
            this.changed(window, cx);
        })
        .detach();
        Self {
            desktop,
            input,
            which: None,
            text: Arc::default(),
            beside,
            listed: cx.focus_handle(),
        }
    }

    pub fn listed(&self) -> &FocusHandle {
        &self.listed
    }

    fn typed(&mut self, input: Entity<TextareaState>, cx: &mut Context<Self>) {
        let typed = input.read(cx).value();
        if *typed != *self.text && self.which.is_some() {
            self.text = typed.as_ref().into();
            let write = ReviewAct::Write(Typed::new(typed.to_string()));
            app::apply(Action::OnReview(write), cx);
        }
        cx.notify();
    }

    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let is_listed = state.review().is_listed;
        let has_diff = state.open_diff().is_some();
        let editing = state.review().editing.clone();
        let chat = state.chat_behind().map(|chat| chat.key.clone());
        let which = editing.as_ref().map(|editing| Which {
            chat,
            id: editing.id,
            path: editing.path.clone(),
            line: editing.line.clone(),
        });
        if which == self.which {
            return;
        }
        self.which = which;
        self.text = editing.map_or_else(Arc::default, |editing| editing.text);
        let text = SharedString::from(self.text.clone());
        let is_editing = self.which.is_some();
        self.input.update(cx, |input, cx| {
            if input.is_composing() {
                platform_ime::cancel_composition(window, cx);
                input.unmark_text(window, cx);
            }
            input.set_value(text, window, cx);
            let end = input.value().len();
            input.set_selected_range(end..end, cx);
            if is_editing {
                input.focus(window, cx);
            }
        });
        if !is_editing {
            if is_listed {
                self.listed.focus(window, cx);
            } else if has_diff {
                self.beside.focus(window, cx);
            }
        }
        cx.notify();
    }
}

impl Render for CommentEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let words = Words(self.desktop.read(cx).state().language);
        let is_composing = self.input.read(cx).is_composing();
        let mut context = KeyContext::default();
        context.add(CONTEXT);
        if is_composing {
            context.add("composing");
        }
        v_flex()
            .key_context(context)
            .on_action(|_: &CancelComment, _, cx| act(ReviewAct::Cancel, cx))
            .on_action(|_: &KeepComposing, _, _| {})
            .w_full()
            .gap(layout::GAP)
            .child(
                Textarea::new(&self.input)
                    .aria_label(words.get(Text::Comment))
                    .bg(cx.theme().background)
                    .rounded(habits(cx).card_radius),
            )
            .child(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap(layout::GAP)
                    .child(
                        Button::new("cancel-comment")
                            .plain(cx)
                            .label(words.get(Text::Cancel))
                            .on_click(|_, _, cx| act(ReviewAct::Cancel, cx)),
                    )
                    .child(
                        Button::new("save-comment")
                            .main(cx)
                            .label(words.get(Text::Save))
                            .on_click(|_, _, cx| act(ReviewAct::Save, cx)),
                    ),
            )
    }
}

fn framed(line: &ShownLine, words: &Words, cx: &App) -> Div {
    let line = line.number().unwrap_or_default();
    v_flex()
        .ml(layout::DIFF_SECTION_INSET)
        .mr(layout::PANEL_INSET)
        .my(layout::GAP)
        .px(layout::WIDE_GAP)
        .py(layout::GAP)
        .gap(layout::TAG_GAP)
        .rounded(habits(cx).card_radius)
        .border_1()
        .border_color(cx.theme().border)
        .bg(theme::color(Token::SurfaceChat, cx))
        .font_family(cx.theme().font_family.clone())
        .child(small_note(&words.counted(Text::YourCommentOn, line), cx))
}

pub fn being_written(
    editing: &EditingComment,
    editor: &Entity<CommentEditor>,
    words: &Words,
    cx: &App,
) -> Div {
    framed(&editing.line, words, cx).child(editor.clone())
}

pub fn kept(comment: &Comment, may_write: bool, words: &Words, cx: &App) -> Div {
    let names = ("edit-comment", "delete-comment");
    framed(&comment.line, words, cx)
        .children(
            comment
                .issue
                .as_ref()
                .map(|issue| told("kept-line-issue", comment.id, issue, words, cx)),
        )
        .child(
            h_flex()
                .w_full()
                .items_start()
                .gap(layout::GAP)
                .child(div().flex_1().min_w_0().child(paragraph(&comment.text)))
                .child(tools(comment.id, names, may_write, words, cx)),
        )
}

pub fn tools(
    id: CommentId,
    (edit, delete): (&'static str, &'static str),
    may_write: bool,
    words: &Words,
    cx: &App,
) -> Div {
    let button = |name: &'static str, icon, label: Text, to_do: ReviewAct| {
        let label = words.get(label);
        title_bar_button((name, u64::from(id)), icon, label, cx)
            .small()
            .tooltip(label)
            .on_click(move |_, _, cx| act(to_do.clone(), cx))
    };
    let edit = button(
        edit,
        MoreIcons::Pencil,
        Text::EditComment,
        ReviewAct::Edit(id),
    );
    let delete = button(
        delete,
        MoreIcons::Trash,
        Text::DeleteComment,
        ReviewAct::Delete(id),
    );
    h_flex()
        .flex_none()
        .children(may_write.then_some(edit))
        .child(delete)
}

pub fn told(name: &'static str, id: CommentId, issue: &LineIssue, words: &Words, cx: &App) -> Div {
    let (title, told) = match issue {
        LineIssue::Changed { now } => {
            let now = now
                .as_ref()
                .map(|now| words.about(Text::LineIsNow, now.trim()));
            (Text::LineHasChanged, now)
        }
        LineIssue::FileGone => (
            Text::CommentFileGone,
            Some(words.get(Text::CommentFileGoneTold).to_owned()),
        ),
        LineIssue::Unreadable => (
            Text::LineNotChecked,
            Some(words.get(Text::LineNotCheckedTold).to_owned()),
        ),
    };
    let mark = div()
        .id((name, u64::from(id)))
        .test_support()
        .flex_none()
        .child(
            Icon::new(IconName::TriangleAlert)
                .size(layout::TROUBLE_MARK)
                .text_color(theme::color(Token::StatusNeedsYou, cx)),
        );
    h_flex()
        .w_full()
        .items_start()
        .gap(layout::TAG_GAP)
        .child(mark.mt(layout::TIGHT_GAP))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(heading(words.get(title), layout::PANEL_TEXT))
                .children(told.map(|told| small_note(&told, cx))),
        )
}

pub fn counted(state: &State, words: &Words) -> String {
    let review = state.review();
    words
        .get(Text::CommentsInFiles)
        .replace("{comments}", &words.comments(review.comments.len()))
        .replace("{files}", &words.files(review.files()))
}
