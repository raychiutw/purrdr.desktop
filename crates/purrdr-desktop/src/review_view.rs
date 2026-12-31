use gpui_kit::component::button::Button;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, Sizable as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Div, Entity, FontWeight, Role, ScrollHandle, Window, div};
use purrdr_desktop_core::{
    Action, Blocked, Comment, Desktop, LineIssue, LineKind, Review, ReviewAct, ReviewBlocked,
    ReviewTold, State, Text, Token, one_line,
};

use crate::comment_view::{CommentEditor, act, counted, told, tools};
use crate::controls::{ButtonLook as _, outlined};
use crate::dialogs::OpensDialogs as _;
use crate::outgoing_view::why_not_sent;
use crate::parts::{Words, explained, heading, note, paragraph, small_note, small_trouble};
use crate::system::habits;
use crate::{app, layout, theme};

pub struct ReviewView {
    desktop: Entity<Desktop>,
    editor: Entity<CommentEditor>,
    list: Entity<ReviewList>,
    dialog: Option<DialogId>,
}

struct ReviewList {
    desktop: Entity<Desktop>,
    editor: Entity<CommentEditor>,
    scroll: ScrollHandle,
}

impl ReviewView {
    pub fn new(
        desktop: Entity<Desktop>,
        editor: Entity<CommentEditor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_in(&desktop, window, |this, _, window, cx| {
            this.changed(window, cx);
        })
        .detach();
        let list = cx.new(|cx| {
            cx.observe(&desktop, |_, _, cx| cx.notify()).detach();
            ReviewList {
                desktop: desktop.clone(),
                editor: editor.clone(),
                scroll: ScrollHandle::new(),
            }
        });
        Self {
            desktop,
            editor,
            list,
            dialog: None,
        }
    }

    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_listed = self.desktop.read(cx).state().review().is_listed;
        if is_listed == self.dialog.is_some() {
            return;
        }
        if let Some(dialog) = self.dialog.take() {
            return window.close_dialog_by_id(dialog, cx);
        }
        let list = self.list.clone();
        self.dialog = Some(window.show_dialog(cx, move |dialog, window, _| {
            let room = window.viewport_size().width - layout::PAGE_INSET * 2.;
            dialog
                .w(layout::REVIEW_WIDTH.min(room))
                .centered()
                .close_button(false)
                .overlay_closable(false)
                .on_ok(|_, _, cx| {
                    act(ReviewAct::Send, cx);
                    false
                })
                .on_cancel(|_, _, cx| {
                    act(ReviewAct::Close, cx);
                    false
                })
                .child(list.clone())
        }));
        self.editor.read(cx).listed().clone().focus(window, cx);
    }
}

impl ReviewList {
    fn comment(&self, comment: &Comment, review: &Review, words: &Words, cx: &App) -> Div {
        let quiet = cx.theme().muted_foreground;
        let name = comment.path.rsplit('/').next().unwrap_or(&comment.path);
        let line = comment.line.number().unwrap_or_default();
        let line = format!("· {}", words.counted(Text::LineNumbered, line));
        let sign = match comment.line.kind {
            LineKind::Same => "  ",
            LineKind::Added => "+ ",
            LineKind::Deleted => "− ",
        };
        let editing = review.editing.as_ref();
        let is_editing = editing.is_some_and(|editing| editing.id == Some(comment.id));
        let names = ("edit-listed", "delete-listed");
        let place = h_flex()
            .flex_1()
            .min_w_0()
            .gap(layout::TAG_GAP)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(one_line(name)),
            )
            .child(div().flex_none().text_color(quiet).child(line));
        let text = if is_editing {
            self.editor.clone().into_any_element()
        } else {
            paragraph(&comment.text).into_any_element()
        };
        v_flex()
            .w_full()
            .p(layout::WIDE_GAP)
            .gap(layout::TAG_GAP)
            .rounded(habits(cx).card_radius)
            .border_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .w_full()
                    .gap(layout::GAP)
                    .text_size(layout::PANEL_TEXT)
                    .child(place)
                    .child(tools(comment.id, names, review.may_write(), words, cx)),
            )
            .child(
                div()
                    .w_full()
                    .px(layout::GAP)
                    .py(layout::FILE_ROW_TOP)
                    .rounded(layout::CONTROL_RADIUS)
                    .bg(theme::color(Token::SurfaceRaised, cx))
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_size(layout::SMALL_TEXT)
                    .text_color(quiet)
                    .child(format!("{sign}{}", comment.line.text)),
            )
            .children(
                comment
                    .issue
                    .as_ref()
                    .map(|issue| told("line-issue", comment.id, issue, words, cx)),
            )
            .child(text)
    }

    fn buttons(&self, review: &Review, words: &Words, cx: &App) -> Div {
        let focus = self.editor.read(cx).listed();
        let is_settled = review.undecided == 0;
        let cancel = Button::new("cancel-review")
            .plain(cx)
            .when(!is_settled, |button| button.track_focus(focus))
            .label(words.get(Text::Cancel))
            .on_click(|_, _, cx| act(ReviewAct::Close, cx));
        let is_unread = |comment: &Comment| comment.issue == Some(LineIssue::Unreadable);
        let again = review.comments.iter().any(is_unread).then(|| {
            Button::new("check-lines-again")
                .plain(cx)
                .label(words.get(Text::TryAgain))
                .disabled(!review.may_send())
                .on_click(|_, _, cx| act(ReviewAct::Send, cx))
        });
        let send = if is_settled {
            Button::new("send-review")
                .main(cx)
                .track_focus(focus)
                .label(words.get(Text::Send))
                .disabled(!review.may_send())
                .on_click(|_, _, cx| act(ReviewAct::Send, cx))
        } else {
            Button::new("send-review-as-is")
                .plain(cx)
                .label(words.get(Text::SendAsIs))
                .disabled(!review.may_send())
                .on_click(|_, _, cx| act(ReviewAct::SendAsIs, cx))
        };
        let checking = review.is_checking.then(|| {
            h_flex()
                .flex_1()
                .gap(layout::GAP)
                .child(Spinner::new().small())
                .child(small_note(words.get(Text::CheckingLines), cx))
        });
        h_flex()
            .w_full()
            .justify_end()
            .gap(layout::GAP)
            .children(checking)
            .child(cancel)
            .children(again)
            .child(send)
    }
}

impl Render for ReviewList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let review = state.review();
        let (title, about) = titled(state, &words);
        let comments = review.comments.iter();
        let comments = comments.map(|comment| self.comment(comment, review, &words, cx));
        let why = review.blocked.map(|why| why_blocked(why, state, &words));
        let room = window.viewport_size().height * layout::REVIEW_ROOM;
        v_flex()
            .w_full()
            .gap(layout::WIDE_GAP)
            .text_size(layout::BODY_TEXT)
            .child(heading(&title, layout::BODY_TEXT))
            .child(note(&about, cx))
            .child(
                div()
                    .relative()
                    .w_full()
                    .child(
                        v_flex()
                            .id("comments-to-send")
                            .role(Role::List)
                            .aria_label(words.get(Text::Comments))
                            .max_h(room)
                            .gap(layout::GAP)
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .children(comments.map(Styled::flex_none)),
                    )
                    .vertical_scrollbar(&self.scroll),
            )
            .children(why.map(|why| small_trouble(&why, cx)))
            .child(self.buttons(review, &words, cx))
    }
}

fn titled(state: &State, words: &Words) -> (String, String) {
    let review = state.review();
    if review.undecided == 0 {
        let title = words.one_or_more(
            Text::SendOneComment,
            Text::SendSomeComments,
            review.comments.len(),
        );
        let chat = state.chat_behind();
        let agent = chat.and_then(|chat| chat.agent.as_deref());
        let name = chat.map_or("", |chat| &*chat.name);
        let about = words
            .get(Text::CommentsGoTo)
            .replace("{agent}", agent.unwrap_or("Agent"));
        return (title, about.replace("{name}", &one_line(name)));
    }
    let undecided = review.comments.iter().filter(|it| it.needs_decision);
    let mut issues = undecided.filter_map(|it| it.issue.as_ref());
    let (one, many, about) = if issues.any(|issue| *issue != LineIssue::Unreadable) {
        (
            Text::OneCommentedLineChanged,
            Text::SomeCommentedLinesChanged,
            Text::CommentedLinesChangedTold,
        )
    } else {
        (
            Text::OneCommentNotChecked,
            Text::SomeCommentsNotChecked,
            Text::CommentsNotCheckedTold,
        )
    };
    let title = words.one_or_more(one, many, review.undecided);
    (title, words.get(about).to_owned())
}

fn why_blocked(why: ReviewBlocked, state: &State, words: &Words) -> String {
    let text = match why {
        ReviewBlocked::Chat(Blocked::ReadOnly) => Text::WatchingCannotComment,
        ReviewBlocked::Chat(Blocked::Offline) => Text::ReconnectToSendComments,
        ReviewBlocked::Chat(Blocked::HostTooOld) => Text::UpdateToSend,
        ReviewBlocked::Chat(Blocked::Herdr) => Text::HerdrToSend,
        ReviewBlocked::Chat(Blocked::ChatClosed | Blocked::NotOffered | Blocked::Source(_)) => {
            Text::ChatClosed
        }
        ReviewBlocked::ConversationChanged => Text::CommentsForAnotherConversation,
    };
    let host = state.chat_behind().map_or("", |chat| &*chat.host);
    words.about(text, host)
}

pub fn review_foot(state: &State, words: &Words, cx: &App) -> Option<Div> {
    let review = state.review();
    let why = review.blocked.map(|why| why_blocked(why, state, words));
    if review.comments.is_empty() {
        let is_shown = state.open_diff().is_some() && !review.may_write();
        let why = why.filter(|_| is_shown)?;
        return Some(foot(cx).child(small_note(&why, cx)));
    }
    let send = Button::new("send-comments")
        .main(cx)
        .label(words.asking(Text::SendCommentsAsk, cx))
        .disabled(!review.may_send())
        .on_click(|_, _, cx| act(ReviewAct::List, cx));
    let outcome = match review.told {
        Some(ReviewTold::Sending) => Some(
            h_flex()
                .gap(layout::GAP)
                .child(Spinner::new().small())
                .child(small_note(words.get(Text::SendingComments), cx)),
        ),
        Some(ReviewTold::NotSent(why)) => {
            let told = small_trouble(words.get(why_not_sent(why, false)), cx);
            Some(div().w_full().child(told))
        }
        Some(ReviewTold::Unsure) => {
            let look = Button::new("check-the-chat")
                .plain(cx)
                .label(words.get(Text::BackToChat))
                .on_click(|_, _, cx| app::apply_later(Action::LeavePage, cx));
            let told = explained(
                IconName::TriangleAlert,
                theme::color(Token::StatusNeedsYou, cx),
                words.get(Text::CommentsMayNotHaveArrived),
                words.get(Text::CommentsMayNotHaveArrivedTold),
                state.open_diff().map(|_| look),
                cx,
            );
            Some(outlined(told, cx))
        }
        None => None,
    };
    let bar = h_flex()
        .w_full()
        .gap(layout::GAP)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(small_note(&counted(state, words), cx)),
        )
        .child(send);
    let foot = foot(cx).children(outcome).child(bar);
    Some(foot.children(why.map(|why| small_note(&why, cx))))
}

fn foot(cx: &App) -> Div {
    v_flex()
        .flex_none()
        .w_full()
        .px(layout::PANEL_INSET)
        .py(layout::WIDE_GAP)
        .gap(layout::GAP)
        .border_t_1()
        .border_color(cx.theme().border)
}
