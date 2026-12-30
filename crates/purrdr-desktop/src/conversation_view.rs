use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::SelectableText;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::TextareaState;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::text::{MarkdownExtensions, TextView, TextViewState, TextViewStyle};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClipboardItem, Context, Div, ElementId, Entity, FocusHandle, FollowMode,
    FontWeight, HighlightStyle, ListAlignment, ListOffset, ListState, Overflow, Pixels, Role,
    SharedString, StyleRefinement, Window, div, list, px, transparent_black,
};
use jiff::{Timestamp, ZonedDateTime};
use purrdr_desktop_core::{
    Action, AgentLetter, AgentLetters, Away, ChatKey, ChatStatus, Code, Conversation,
    ConversationPhase, Desktop, HostStatus, Language, NotReloaded, Outgoing, Place, Row,
    RowContent, RowId, SourceTrouble, State, StepResult, Steps, Text, Token, ToolStep, UserSaid,
    ViewAct, Viewer, images, opens_outside, told_moment, told_time,
};

use crate::composer::Composer;
use crate::controls::{ButtonLook as _, edged};
use crate::host_status::{about_herdr, moment_in_a_sentence, told};
use crate::menu::{Choice, Menu, has_context_menu};
use crate::new_chat_view::mode_told;
use crate::outgoing_view::outgoing;
use crate::parts::{
    Command, CopyButton, CopyLook, UPDATE, Words, explained, labelled, note, notices, set_apart,
    try_again,
};
use crate::request_view::RequestView;
use crate::system::habits;
use crate::{app, layout, theme};

const PARSED_AT_ONCE: usize = 4096;
const NEAR_THE_START: usize = 8;
const TAB: &str = "    ";

pub struct ConversationView {
    desktop: Entity<Desktop>,
    viewer: Viewer,
    focus: FocusHandle,
    composer: Entity<Composer>,
    chat: Option<ChatKey>,
    rows: Arc<Vec<Arc<Row>>>,
    outgoing: Vec<Outgoing>,
    list: ListState,
    long: HashMap<RowId, (Arc<Row>, Entity<TextViewState>)>,
    request: Entity<RequestView>,
}

impl ConversationView {
    pub fn new(
        desktop: Entity<Desktop>,
        viewer: Viewer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        let composer = cx.new(|cx| Composer::new(desktop.clone(), viewer.clone(), window, cx));
        let request =
            cx.new(|cx| RequestView::new(desktop.clone(), viewer.clone(), focus.clone(), cx));
        let mut this = Self {
            desktop,
            viewer,
            focus,
            composer,
            chat: None,
            rows: Arc::default(),
            outgoing: Vec::new(),
            list: Self::following_list(0, cx),
            long: HashMap::new(),
            request,
        };
        this.follow(cx);
        cx.observe(&this.desktop.clone(), |this, _, cx| {
            this.follow(cx);
            cx.notify();
        })
        .detach();
        this
    }

    pub fn request(&self) -> &Entity<RequestView> {
        &self.request
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        let state = self.desktop.read(cx).state();
        let chat = state.chat_in(&self.viewer);
        if chat.is_some_and(|chat| !chat.abilities.writes()) {
            return window.focus(&self.focus, cx);
        }
        self.composer
            .update(cx, |composer, cx| composer.focus(window, cx));
    }

    pub fn composer_input(&self, cx: &App) -> Entity<TextareaState> {
        self.composer.read(cx).input()
    }

    fn following_list(count: usize, cx: &Context<Self>) -> ListState {
        let list = ListState::new(count, ListAlignment::Bottom, layout::DRAWN_AHEAD);
        list.set_follow_mode(FollowMode::Tail);
        let view = cx.weak_entity();
        list.set_scroll_handler(move |_, _, cx| {
            let view = view.clone();
            cx.defer(move |cx| {
                view.update(cx, |_, cx| cx.notify()).ok();
            });
        });
        list
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let Some(view) = state.view(&self.viewer) else {
            return;
        };
        let conversation = &view.conversation;
        let chat = state.chat_in(&self.viewer).map(|chat| chat.key.clone());
        let rows = match conversation.phase {
            ConversationPhase::Open => conversation.rows.clone(),
            _ => Arc::default(),
        };
        let outgoing = match conversation.phase {
            ConversationPhase::Loading => Vec::new(),
            _ => view.composer.outgoing.clone(),
        };
        let has_sent = outgoing
            .last()
            .is_some_and(|last| self.outgoing.iter().all(|known| known.id != last.id));
        let place = conversation.place.as_ref();
        if chat != self.chat || self.rows.is_empty() || rows.is_empty() {
            self.list = Self::following_list(count(&rows, &outgoing), cx);
            self.long.clear();
            if let Some(place) = place
                && let Some(row) = conversation.position(&place.row)
                && !rows.is_empty()
            {
                self.go_to(row, px(place.offset));
            }
        } else {
            self.change(&rows, conversation);
            let old = usize::from(!self.outgoing.is_empty());
            let new = usize::from(!outgoing.is_empty());
            if old != new {
                self.list.splice(rows.len()..rows.len() + old, new);
            } else if outgoing != self.outgoing {
                self.list.remeasure_items(rows.len()..rows.len() + new);
            }
        }
        let is_same_chat = chat == self.chat;
        self.chat = chat;
        self.rows = rows;
        self.outgoing = outgoing;
        if has_sent && is_same_chat {
            self.go_to_latest(cx);
        }
    }

    fn change(&self, rows: &[Arc<Row>], conversation: &Conversation) {
        let Some((old, new)) = changed(&self.rows, rows) else {
            return;
        };
        let top = self.list.logical_scroll_top();
        let anchor = (!self.list.is_following_tail() && old.contains(&top.item_ix)).then(|| {
            let kept = self.rows[top.item_ix..].iter();
            let mut kept = kept.map(|row| conversation.position(&row.id)).zip(0..);
            kept.find_map(|(position, passed)| Some((position?, passed)))
        });
        if old.len() == new.len() {
            self.list.remeasure_items(old);
        } else {
            self.list.splice(old, new.len());
        }
        match anchor {
            Some(Some((row, 0))) => self.go_to(row, top.offset_in_item),
            Some(Some((row, _))) => self.go_to(row, px(0.)),
            _ => {}
        }
    }

    fn go_to(&self, row: usize, offset: Pixels) {
        self.list.scroll_to(ListOffset {
            item_ix: row,
            offset_in_item: offset,
        });
    }

    pub fn turn_page(&mut self, pages: f32, cx: &mut Context<Self>) {
        let height = self.list.viewport_bounds().size.height;
        let is_at_end = self.list.logical_scroll_top().item_ix >= count(&self.rows, &self.outgoing);
        if is_at_end && pages < 0. {
            self.list.scroll_by(-height);
        }
        self.list.scroll_by((height - layout::PAGE_OVERLAP) * pages);
        cx.notify();
    }

    pub fn go_to_latest(&mut self, cx: &mut Context<Self>) {
        self.list.set_follow_mode(FollowMode::Tail);
        self.list.scroll_to_end();
        cx.notify();
    }

    fn is_away_from_latest(&self) -> bool {
        self.list.max_offset_for_scrollbar().y > px(0.)
            && !self.list.is_following_tail()
            && !self.list.is_scrolled_to_end().unwrap_or(false)
    }

    fn remember_place(&self, cx: &mut Context<Self>) {
        let Some(chat) = self.chat.clone().filter(|_| !self.rows.is_empty()) else {
            return;
        };
        if self.viewer != Viewer::Main {
            return;
        }
        let top = self.list.logical_scroll_top();
        let row = self.rows.get(top.item_ix);
        let place = row.filter(|_| self.is_away_from_latest()).map(|row| Place {
            row: row.id.clone(),
            offset: top.offset_in_item.as_f32(),
        });
        app::left_at(chat, place, cx);
    }

    fn row(&mut self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let state = self.desktop.read(cx).state();
        let Some(row) = self.rows.get(index).cloned() else {
            return self.waiting(state, cx);
        };
        let Some(view) = state.view(&self.viewer) else {
            return div().into_any_element();
        };
        let conversation = &view.conversation;
        let words = Words(state.language);
        let starts = conversation.starts_message(index);
        let wants_older = index < NEAR_THE_START && conversation.can_load_older();
        let agent = state
            .chat_in(&self.viewer)
            .and_then(|chat| chat.agent.clone());
        let agent = agent.unwrap_or_else(|| "Agent".to_owned());
        if wants_older {
            app::act_later(&self.viewer, ViewAct::LoadOlderMessages, cx);
        }
        let id = SharedString::from(row.id.as_str().to_owned());
        let shown = match &row.content {
            RowContent::Time(at) => {
                aside(&told_moment(*at, &ZonedDateTime::now(), words.0), &id, cx)
            }
            RowContent::Away(away) => away_line(*away, &id, &self.viewer, &words, cx),
            RowContent::Notice(notice) => aside(&notice.text(words.0), &id, cx),
            RowContent::User(said) => mine(said, &id, &words, cx),
            RowContent::Prose(text) => {
                let view = self.prose(&row, text, &id, cx);
                let label = format!("{agent}: {}", text.trim());
                bubble(&id, label, Token::BubbleAgent, Token::OnBubbleAgent, cx)
                    .child(view.style(prose_style(cx)))
                    .into_any_element()
            }
            RowContent::Code(code) => code_card(code, &id, &words, cx),
            RowContent::Table(text) => {
                let view = self.prose(&row, text, &id, cx);
                labelled(id.clone(), Role::Table, words.get(Text::Table).into())
                    .w(layout::SAID_WIDTH)
                    .child(view.style(table_style(cx)))
                    .into_any_element()
            }
            RowContent::Quiet => nothing_to_report(&id, &words, cx),
            RowContent::AgentLetters(letters) => {
                letters_card(letters, &row.id, &id, &self.viewer, &words, cx)
            }
            RowContent::Steps(steps) => steps_card(steps, &row.id, &id, &self.viewer, &words, cx),
        };
        let is_mine = matches!(row.content, RowContent::User(_));
        let copy = starts.then(|| self.copy_message(&row.id, &id, &words));
        let line = h_flex()
            .group("message")
            .w_full()
            .max_w(layout::CONVERSATION_WIDTH)
            .items_start()
            .gap(layout::GAP)
            .when(is_mine, |line| line.justify_end().children(copy.clone()))
            .child(shown)
            .when(!is_mine, |line| line.children(copy));
        h_flex()
            .w_full()
            .justify_center()
            .px(layout::PAGE_INSET)
            .pt(layout::MESSAGE_GAP)
            .child(line)
            .into_any_element()
    }

    fn waiting(&self, state: &State, cx: &App) -> AnyElement {
        let shown = self.chat.as_ref().map(|chat| {
            let words = Words(state.language);
            outgoing(chat, &self.outgoing, &words, cx)
        });
        h_flex()
            .w_full()
            .justify_center()
            .px(layout::PAGE_INSET)
            .pt(layout::MESSAGE_GAP)
            .children(shown)
            .into_any_element()
    }

    fn prose(
        &mut self,
        row: &Arc<Row>,
        text: &str,
        id: &SharedString,
        cx: &mut Context<Self>,
    ) -> TextView {
        let view = if text.len() <= PARSED_AT_ONCE {
            TextView::markdown(part(id, "text"), text.to_owned())
        } else {
            let known = self.long.get_mut(&row.id);
            let state = match known {
                Some((shown, state)) => {
                    if shown != row {
                        *shown = row.clone();
                        state.update(cx, |state, cx| state.set_text(text, cx));
                    }
                    state.clone()
                }
                None => {
                    let state = cx.new(|cx| TextViewState::markdown(text, cx));
                    cx.observe(&state, |_, _, cx| cx.notify()).detach();
                    let kept = (row.clone(), state.clone());
                    self.long.insert(row.id.clone(), kept);
                    state
                }
            };
            TextView::new(&state)
        };
        view.selectable(true)
            .markdown_extensions(MarkdownExtensions::default().raw_html(false))
            .link(|link, _| opens_outside(&link.url).then(|| link.clone()))
            .link_tooltip(|link, window, cx| Tooltip::new(link.clone()).build(window, cx))
            .on_link_click(|link, _, _, cx| {
                if opens_outside(link) {
                    cx.open_url(link);
                }
            })
    }

    fn copy_message(&self, row: &RowId, id: &SharedString, words: &Words) -> CopyButton {
        let (desktop, viewer, row) = (self.desktop.clone(), self.viewer.clone(), row.clone());
        let text = move |cx: &App| {
            let view = desktop.read(cx).state().view(&viewer)?;
            view.conversation.message(&row).map(str::to_owned)
        };
        let id = part(id, "copy-message");
        CopyButton::new(id, Text::CopyMessage, CopyLook::OnHover, words, text)
    }

    fn center(&self, state: &State, words: &Words, cx: &App) -> Option<AnyElement> {
        let conversation = &state.view(&self.viewer)?.conversation;
        let text = match conversation.phase {
            ConversationPhase::Open | ConversationPhase::NothingYet
                if !self.outgoing.is_empty() =>
            {
                return None;
            }
            ConversationPhase::Open if self.rows.is_empty() => Text::NothingSaidYet,
            ConversationPhase::Open => return None,
            ConversationPhase::Loading => Text::LoadingConversation,
            ConversationPhase::NothingYet => Text::NothingSaidYet,
            ConversationPhase::Unreadable => Text::ConversationUnreadable,
            ConversationPhase::HostTooOld => Text::UpdateToRead,
            ConversationPhase::NotOffered => Text::ReadOnlyInSource,
        };
        let source = state.chat_in(&self.viewer)?.source_name();
        let page = v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .text_center()
            .gap(layout::GUIDE_GAP)
            .px(layout::PAGE_INSET)
            .child(note(&words.about(text, source), cx))
            .when(
                conversation.phase == ConversationPhase::HostTooOld,
                |page| {
                    page.child(
                        div()
                            .w_full()
                            .max_w(layout::GUIDE_WIDTH)
                            .child(Command::new("update-command", UPDATE, words)),
                    )
                    .child(note(words.get(Text::HowToUpdate), cx))
                },
            )
            .when(!self.outgoing.is_empty(), |page| {
                page.child(self.waiting(state, cx))
            });
        Some(page.into_any_element())
    }

    fn messages(&self, words: &Words, cx: &mut Context<Self>) -> AnyElement {
        let away = self.is_away_from_latest();
        let rows = list(
            self.list.clone(),
            cx.processor(|this, index, _, cx| this.row(index, cx)),
        );
        div()
            .id("messages")
            .role(Role::Log)
            .relative()
            .size_full()
            .child(rows.size_full())
            .vertical_scrollbar(&self.list)
            .when(away, |messages| {
                messages.child(
                    h_flex()
                        .absolute()
                        .bottom(layout::GAP)
                        .w_full()
                        .justify_center()
                        .child(
                            Button::new("latest-message")
                                .plain(cx)
                                .icon(IconName::ArrowDown)
                                .rounded(layout::CONTROL_SIZE)
                                .bg(theme::color(Token::SurfaceRaised, cx))
                                .accessibility_label(words.get(Text::LatestMessage))
                                .tooltip(words.get(Text::LatestMessage))
                                .on_click(cx.listener(|this, _, _, cx| this.go_to_latest(cx))),
                        ),
                )
            })
            .into_any_element()
    }
}

impl Render for ConversationView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.remember_place(cx);
        let state = self.desktop.read(cx).state().clone();
        let words = Words(state.language);
        let content = match self.center(&state, &words, cx) {
            Some(center) => center,
            None => self.messages(&words, cx),
        };
        let notices = notices(&state, &words, cx);
        let view = state.view(&self.viewer);
        let loading_older = view.is_some_and(|view| view.conversation.loading_older);
        let loading_older = loading_older && !self.rows.is_empty();
        let mode_not_applied = (self.viewer == Viewer::Main)
            .then(|| mode_not_applied(&state, &words, cx))
            .flatten();
        let chat = state.chat_in(&self.viewer);
        let has_composer = chat.is_none_or(|chat| {
            let is_working = chat.status == ChatStatus::Working;
            chat.abilities.writes() || (chat.abilities.stops && is_working)
        });
        let near_start = self.list.logical_scroll_top().item_ix < NEAR_THE_START;
        v_flex()
            .size_full()
            .track_focus(&self.focus)
            .bg(cx.theme().background)
            .pt(habits(cx).title_bar_height)
            .child(
                div()
                    .flex_none()
                    .w_full()
                    .border_t_1()
                    .border_color(cx.theme().border),
            )
            .children(banner(&state, &self.viewer, &words, cx))
            .children(notices.into_iter().map(|notice| {
                div()
                    .flex_none()
                    .w_full()
                    .max_w(layout::GUIDE_WIDTH)
                    .mx_auto()
                    .pt(layout::MESSAGE_GAP)
                    .child(notice)
            }))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(content)
                    .when(loading_older && near_start, |content| {
                        content.child(loading_earlier(&words, cx))
                    }),
            )
            .child(self.request.clone())
            .when(has_composer, |page| {
                page.child(
                    v_flex()
                        .flex_none()
                        .w_full()
                        .max_w(layout::CONVERSATION_WIDTH + layout::PAGE_INSET * 2.)
                        .mx_auto()
                        .px(layout::PAGE_INSET)
                        .py(layout::WIDE_GAP)
                        .gap(layout::WIDE_GAP)
                        .children(mode_not_applied)
                        .child(self.composer.clone()),
                )
            })
    }
}

fn mode_not_applied(state: &State, words: &Words, cx: &App) -> Option<Div> {
    let (name, _) = mode_told(state.mode_not_applied()?)?;
    let title = words.about(Text::ModeNotApplied, words.get(name));
    let color = theme::color(Token::StatusNeedsYou, cx);
    let (icon, told) = (IconName::TriangleAlert, words.get(Text::ModeNotAppliedTold));
    Some(explained(icon, color, &title, told, None, cx))
}

fn count(rows: &[Arc<Row>], outgoing: &[Outgoing]) -> usize {
    rows.len() + usize::from(!outgoing.is_empty())
}

fn changed(old: &[Arc<Row>], new: &[Arc<Row>]) -> Option<(Range<usize>, Range<usize>)> {
    let same = |(old, new): &(&Arc<Row>, &Arc<Row>)| old == new;
    let start = old.iter().zip(new).take_while(same).count();
    let (old_rest, new_rest) = (&old[start..], &new[start..]);
    let end = old_rest.iter().rev().zip(new_rest.iter().rev());
    let end = end.take_while(same).count();
    let (old, new) = (start..old.len() - end, start..new.len() - end);
    (!old.is_empty() || !new.is_empty()).then_some((old, new))
}

fn banner(state: &State, viewer: &Viewer, words: &Words, cx: &App) -> Option<AnyElement> {
    let chat = state.chat_in(viewer)?;
    let host = chat.key.host();
    let host = state.hosts.iter().find(|known| known.id == *host)?;
    let (status, told) = match chat.abilities.has_tab {
        true => (host.herdr_status(), about_herdr(host)),
        false => (host.status, told(host)),
    };
    let trouble = chat.source_trouble().map(source_is);
    let trouble = trouble.filter(|_| status == HostStatus::Connected);
    let conversation = &state.view(viewer)?.conversation;
    if let (HostStatus::Connected, Some(kept), None) = (status, conversation.not_reloaded, trouble)
    {
        return Some(not_reloaded(kept, viewer, words, cx));
    }
    let (text, waits) = match status {
        HostStatus::Connected if let Some(trouble) = trouble => (trouble, false),
        HostStatus::Connected if conversation.is_behind => (Text::ConversationBehind, true),
        HostStatus::Connected | HostStatus::Removing => return None,
        HostStatus::Reconnecting => (Text::LostConnection, true),
        HostStatus::Connecting => (Text::Connecting, true),
        _ => (told.help, false),
    };
    let color = theme::color(Token::StatusNeedsYou, cx);
    let icon = if waits {
        IconName::LoaderCircle
    } else {
        IconName::TriangleAlert
    };
    let text = SharedString::from(words.about(text, chat.source_name()));
    let banner = stripe(text.clone(), cx)
        .text_color(color)
        .child(Icon::new(icon).small().flex_none())
        .child(div().min_w_0().child(text))
        .children(
            told.can_retry
                .then(|| try_again("retry-chat-host", host, words, cx)),
        );
    Some(banner.into_any_element())
}

pub fn source_is(trouble: SourceTrouble) -> Text {
    match trouble {
        SourceTrouble::NotRunning => Text::SourceNotRunning,
        SourceTrouble::ReconnectRequired => Text::SourceNeedsPairing,
        SourceTrouble::UnsupportedVersion => Text::SourceTooOld,
        SourceTrouble::Unknown => Text::SourceUnclear,
    }
}

fn stripe(told: SharedString, cx: &App) -> impl ParentElement + Styled + IntoElement + use<> {
    labelled("conversation-banner", Role::Status, told)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w_full()
        .gap(layout::GAP)
        .px(layout::PAGE_INSET)
        .py(layout::GAP)
        .bg(theme::color(Token::NeedsYouWash, cx))
}

fn not_reloaded(kept: NotReloaded, viewer: &Viewer, words: &Words, cx: &App) -> AnyElement {
    let title = words.get(Text::ConversationNotReloaded);
    let since = kept.read_at.map(|at| {
        let time = moment_in_a_sentence(at, &ZonedDateTime::now(), words);
        words.get(Text::ShowingWhatWasRead).replace("{time}", &time)
    });
    let told = match &since {
        Some(since) => format!("{title}. {since}"),
        None => title.to_owned(),
    };
    let color = theme::color(Token::StatusNeedsYou, cx);
    let again = Action::InView(viewer.clone(), ViewAct::ReloadConversation);
    stripe(told.into(), cx)
        .child(
            Icon::new(IconName::TriangleAlert)
                .small()
                .flex_none()
                .text_color(color),
        )
        .child(
            div()
                .text_color(color)
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .children(since.map(|since| div().min_w_0().child(format!("· {since}"))))
        .child(
            Button::new("reload-conversation")
                .plain(cx)
                .small()
                .flex_none()
                .label(words.get(Text::TryAgain))
                .accessibility_label(words.get(Text::TryConversationAgain))
                .on_click(move |_, _, cx| app::apply_later(again.clone(), cx)),
        )
        .into_any_element()
}

fn loading_earlier(words: &Words, cx: &App) -> impl IntoElement + use<> {
    let text = words.get(Text::LoadingEarlier);
    h_flex()
        .absolute()
        .top(layout::GAP)
        .w_full()
        .justify_center()
        .child(
            labelled("loading-earlier", Role::Status, text.into())
                .px(layout::WIDE_GAP)
                .py(layout::TIGHT_GAP)
                .rounded(layout::BUBBLE_RADIUS)
                .bg(theme::color(Token::SurfaceRaised, cx))
                .text_size(layout::SMALL_TEXT)
                .text_color(cx.theme().muted_foreground)
                .child(text),
        )
}

fn aside(text: &str, id: &SharedString, cx: &App) -> AnyElement {
    let text = SharedString::from(text.to_owned());
    labelled(id.clone(), Role::Label, text.clone())
        .w_full()
        .text_center()
        .text_size(layout::SMALL_TEXT)
        .text_color(cx.theme().muted_foreground)
        .child(text)
        .into_any_element()
}

fn away_line(
    away: Away,
    id: &SharedString,
    viewer: &Viewer,
    words: &Words,
    cx: &App,
) -> AnyElement {
    let viewer = viewer.clone();
    let text = SharedString::from(away.text(|text| words.asking(text, cx)));
    let line = || div().flex_1().h_px().bg(cx.theme().border);
    let quiet = cx.theme().muted_foreground;
    let told = match away {
        Away::Reading => labelled(id.clone(), Role::Label, text.clone())
            .px(layout::WIDE_GAP)
            .text_size(layout::AWAY_TEXT)
            .text_color(quiet)
            .child(text)
            .into_any_element(),
        Away::Done { is_folded, .. } => {
            let icon = if is_folded {
                IconName::ChevronRight
            } else {
                IconName::ChevronDown
            };
            Button::new(part(id, "toggle"))
                .ghost()
                .h(layout::CONTROL_SIZE)
                .px(layout::WIDE_GAP)
                .accessibility_label(text.clone())
                .aria_expanded(!is_folded)
                .child(
                    h_flex()
                        .gap(layout::GAP)
                        .child(
                            div()
                                .text_size(layout::AWAY_TEXT)
                                .text_color(quiet)
                                .child(text),
                        )
                        .child(
                            Icon::new(icon)
                                .xsmall()
                                .text_color(theme::color(Token::AccentText, cx)),
                        ),
                )
                .on_click(move |_, _, cx| app::act_later(&viewer, ViewAct::ToggleAway, cx))
                .into_any_element()
        }
    };
    h_flex()
        .w_full()
        .child(line())
        .child(told)
        .child(line())
        .into_any_element()
}

fn bubble(
    id: &SharedString,
    label: String,
    fill: Token,
    text: Token,
    cx: &App,
) -> impl ParentElement + Styled + IntoElement + use<> {
    labelled(id.clone(), Role::Label, label.into())
        .min_w_0()
        .max_w(layout::SAID_WIDTH)
        .px(layout::BUBBLE_INSET)
        .py(layout::BUBBLE_TOP)
        .rounded(layout::BUBBLE_RADIUS)
        .bg(theme::color(fill, cx))
        .text_color(theme::color(text, cx))
        .map(|shown| {
            if fill == Token::BubbleAgent {
                edged(shown, cx)
            } else {
                shown
            }
        })
}

fn card(
    id: &SharedString,
    label: String,
    cx: &App,
) -> impl ParentElement + Styled + IntoElement + use<> {
    labelled(id.clone(), Role::Group, label.into())
        .flex()
        .flex_col()
        .flex_none()
        .w(layout::SAID_WIDTH)
        .overflow_hidden()
        .rounded(habits(cx).card_radius)
        .bg(theme::color(Token::SurfaceRaised, cx))
}

pub fn mine(said: &UserSaid, id: &SharedString, words: &Words, cx: &App) -> AnyElement {
    let attached = (said.images > 0).then(|| images(said.images, words.0));
    let attached: Vec<_> = attached.into_iter().chain(said.files.clone()).collect();
    let parts = Some(&said.text).filter(|text| !text.is_empty());
    let label = parts.into_iter().chain(&attached).cloned();
    let label = label.collect::<Vec<_>>().join(", ");
    let label = format!("{}: {label}", words.get(Text::You));
    let selection = theme::color(Token::OnBubbleUser, cx).opacity(0.25);
    bubble(id, label, Token::BubbleUser, Token::OnBubbleUser, cx)
        .when(!said.text.is_empty(), |bubble| {
            bubble.child(
                SelectableText::new(part(id, "text"), on_screen(&said.text))
                    .in_paint_order()
                    .selection_color(selection),
            )
        })
        .children(
            attached
                .into_iter()
                .map(|name| div().text_size(layout::SMALL_TEXT).child(name)),
        )
        .into_any_element()
}

fn code_card(code: &Code, id: &SharedString, words: &Words, cx: &App) -> AnyElement {
    let name = code.language.clone();
    let label = match &name {
        Some(name) => format!("{}: {name}", words.get(Text::Code)),
        None => words.get(Text::Code).to_owned(),
    };
    let name = name.unwrap_or_else(|| words.get(Text::Code).to_owned());
    let text = code.text.clone();
    let colors = code.colors.iter().map(|(range, token)| {
        let color = theme::color(*token, cx);
        (range.clone(), HighlightStyle::color(color))
    });
    let source = SelectableText::new(part(id, "text"), code.shown.clone())
        .in_paint_order()
        .highlights(colors);
    card(id, label, cx)
        .px(layout::WIDE_GAP)
        .py(layout::GAP)
        .gap(layout::TIGHT_GAP)
        .child(
            h_flex()
                .justify_between()
                .gap(layout::GAP)
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(layout::SMALL_TEXT)
                        .text_color(cx.theme().muted_foreground)
                        .child(name),
                )
                .child(CopyButton::new(
                    part(id, "copy-code"),
                    Text::CopyCode,
                    CopyLook::Beside(words.get(Text::Copy)),
                    words,
                    move |_| Some(text.clone()),
                )),
        )
        .child(source_text(id, source, cx))
        .into_any_element()
}

fn source_text(id: &SharedString, text: SelectableText, cx: &App) -> AnyElement {
    div()
        .id(part(id, "source"))
        .w_full()
        .overflow_x_scroll()
        .restrict_scroll_to_axis()
        .whitespace_nowrap()
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(layout::LAST_MESSAGE_TEXT)
        .child(text)
        .into_any_element()
}

fn steps_card(
    steps: &Steps,
    row: &RowId,
    id: &SharedString,
    viewer: &Viewer,
    words: &Words,
    cx: &App,
) -> AnyElement {
    let (summary, count) = (steps.summary(words.0), steps.count(words.0));
    let failed = steps.has_failed().then(|| words.get(Text::StepFailed));
    let label = [Some(summary.as_str()), Some(count.as_str()), failed];
    let label = label.into_iter().flatten().collect::<Vec<_>>().join(", ");
    let quiet = cx.theme().muted_foreground;
    let icon = if steps.unfolded {
        IconName::ChevronDown
    } else {
        IconName::ChevronRight
    };
    let (row, viewer) = (row.clone(), viewer.clone());
    let header = Button::new(part(id, "toggle"))
        .ghost()
        .w_full()
        .h(layout::STEPS_HEIGHT)
        .accessibility_label(label)
        .aria_expanded(steps.unfolded)
        .child(
            h_flex()
                .w_full()
                .gap(layout::GAP)
                .child(Icon::new(icon).small().text_color(quiet))
                .child(div().flex_1().min_w_0().truncate().child(summary))
                .when(failed.is_some(), |header| header.child(failure(cx)))
                .child(div().flex_none().text_color(quiet).child(count)),
        )
        .on_click(move |_, _, cx| {
            app::act_later(&viewer, ViewAct::ToggleSteps(row.clone()), cx);
        });
    let shown = steps.all.iter().filter(|_| steps.unfolded).enumerate();
    card(id, words.get(Text::StepResult).to_owned(), cx)
        .child(header)
        .children(shown.map(|(place, step)| {
            let id = SharedString::from(format!("{id}-{place}"));
            step_card(step, &id, words, cx)
        }))
        .into_any_element()
}

fn nothing_to_report(id: &SharedString, words: &Words, cx: &App) -> AnyElement {
    let text = words.get(Text::NothingToReport);
    labelled(id.clone(), Role::Label, text.into())
        .text_size(layout::SMALL_TEXT)
        .text_color(cx.theme().muted_foreground)
        .child(text)
        .into_any_element()
}

fn letters_card(
    letters: &AgentLetters,
    row: &RowId,
    id: &SharedString,
    viewer: &Viewer,
    words: &Words,
    cx: &App,
) -> AnyElement {
    let (title, about) = (letters.title(words.0), letters.about(words.0));
    let now = ZonedDateTime::now();
    let time = letters.at().map(|at| told_shortly(at, &now, words.0));
    let label = [Some(&title), about.as_ref(), time.as_ref()];
    let label = label.into_iter().flatten().cloned().collect::<Vec<_>>();
    let label = label.join(match words.0 {
        Language::English => ", ",
        Language::TraditionalChinese => "，",
    });
    let quiet = cx.theme().muted_foreground;
    let icon = match letters.unfolded {
        true => IconName::ChevronDown,
        false => IconName::ChevronRight,
    };
    let (row, viewer) = (row.clone(), viewer.clone());
    let header = Button::new(part(id, "toggle"))
        .ghost()
        .w_full()
        .h_auto()
        .min_h(layout::STEPS_HEIGHT)
        .py(layout::TIGHT_GAP)
        .accessibility_label(label)
        .aria_expanded(letters.unfolded)
        .child(
            h_flex()
                .w_full()
                .gap(layout::GAP)
                .child(
                    Icon::new(MoreIcons::User)
                        .small()
                        .flex_none()
                        .text_color(quiet),
                )
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .flex_wrap()
                        .gap_x(layout::GAP)
                        .whitespace_normal()
                        .child(
                            div()
                                .max_w_full()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .children(
                            about.map(|about| div().max_w_full().text_color(quiet).child(about)),
                        ),
                )
                .children(time.map(|time| {
                    div()
                        .flex_none()
                        .text_size(layout::SMALL_TEXT)
                        .text_color(quiet)
                        .child(time)
                }))
                .child(Icon::new(icon).small().flex_none().text_color(quiet)),
        )
        .on_click(move |_, _, cx| {
            app::act_later(&viewer, ViewAct::ToggleSteps(row.clone()), cx);
        });
    let is_alone = letters.all.len() == 1;
    let header = match &letters.all[..] {
        [only] => can_be_copied(part(id, "head"), header, only, letters, words, cx),
        _ => can_all_be_copied(part(id, "head"), header, letters, words, cx),
    };
    let shown = letters.all.iter().filter(|_| letters.unfolded).enumerate();
    card(id, words.get(Text::AgentMessages).to_owned(), cx)
        .child(header)
        .children(shown.map(|(place, letter)| {
            let id = SharedString::from(format!("{id}-{place}"));
            let shown = letter_card(letter, is_alone, &id, &now, words, cx);
            can_be_copied(part(&id, "letter"), shown, letter, letters, words, cx)
        }))
        .into_any_element()
}

fn letter_card(
    letter: &AgentLetter,
    is_alone: bool,
    id: &SharedString,
    now: &ZonedDateTime,
    words: &Words,
    cx: &App,
) -> Div {
    let quiet = cx.theme().muted_foreground;
    let copied = letter.copied();
    let copy = match habits(cx).uses_system_panels {
        true => Text::Copy,
        false => Text::CopyThere,
    };
    let subject = letter.subject.as_ref();
    let heading = (!is_alone).then(|| {
        let time = letter.at.map(|at| told_shortly(at, now, words.0));
        h_flex()
            .w_full()
            .items_start()
            .gap(layout::GAP)
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .flex_wrap()
                    .gap_x(layout::GAP)
                    .child(
                        div()
                            .max_w_full()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(letter.who(words.0).to_owned()),
                    )
                    .children(subject.map(|subject| {
                        div().max_w_full().text_color(quiet).child(subject.clone())
                    })),
            )
            .children(time.map(|time| {
                div()
                    .flex_none()
                    .text_size(layout::SMALL_TEXT)
                    .text_color(quiet)
                    .child(time)
            }))
    });
    let body = Some(&letter.body).filter(|body| !body.is_empty());
    v_flex()
        .w_full()
        .gap(layout::TIGHT_GAP)
        .px(layout::WIDE_GAP)
        .py(layout::GAP)
        .border_t_1()
        .border_color(cx.theme().border)
        .children(heading)
        .children(body.map(|body| {
            let text = SelectableText::new(part(id, "text"), on_screen(body)).in_paint_order();
            set_apart(part(id, "body"), text)
        }))
        .child(h_flex().w_full().justify_end().child(CopyButton::new(
            part(id, "copy-letter"),
            Text::CopyMessage,
            CopyLook::Beside(words.get(copy)),
            words,
            move |_| Some(copied.clone()),
        )))
}

fn can_be_copied(
    id: ElementId,
    shown: impl IntoElement,
    letter: &AgentLetter,
    letters: &AgentLetters,
    words: &Words,
    cx: &App,
) -> AnyElement {
    let is_mac = habits(cx).uses_system_panels;
    let one = match is_mac {
        true => Text::CopyThisMessage,
        false => Text::CopyThisMessageThere,
    };
    let mut choices = vec![(words.get(one).to_owned(), letter.copied())];
    if letters.all.len() > 1 {
        choices.push(copy_all(letters, words, cx));
    }
    offers_copies(id, shown, choices, cx)
}

fn can_all_be_copied(
    id: ElementId,
    shown: impl IntoElement,
    letters: &AgentLetters,
    words: &Words,
    cx: &App,
) -> AnyElement {
    offers_copies(id, shown, vec![copy_all(letters, words, cx)], cx)
}

fn copy_all(letters: &AgentLetters, words: &Words, cx: &App) -> (String, String) {
    let all = match habits(cx).uses_system_panels {
        true => Text::CopyAllMessages,
        false => Text::CopyAllMessagesThere,
    };
    let name = words.counted(all, letters.all.len());
    (name, letters.copied(words.0))
}

fn offers_copies(
    id: ElementId,
    shown: impl IntoElement,
    choices: Vec<(String, String)>,
    cx: &App,
) -> AnyElement {
    let menu = move |_: &mut Window, _: &mut App| {
        let choices = choices.iter().cloned();
        choices.fold(Menu::new(), |menu, (name, copied)| {
            menu.choice(Choice::new(name).on_choose(move |_, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
            }))
        })
    };
    has_context_menu(div().id(id).w_full().child(shown), menu, cx)
}

fn told_shortly(at: Timestamp, now: &ZonedDateTime, language: Language) -> String {
    let day = at.to_zoned_datetime(now.time_zone().clone()).date();
    match day >= now.date() {
        true => told_time(at, now, language),
        false => told_moment(at, now, language),
    }
}

fn step_card(step: &ToolStep, id: &SharedString, words: &Words, cx: &App) -> AnyElement {
    let title = step.title(words.0);
    let label = format!("{title}: {}", step.input());
    labelled(id.clone(), Role::Group, label.into())
        .flex()
        .flex_col()
        .w_full()
        .gap(layout::TIGHT_GAP)
        .px(layout::WIDE_GAP)
        .py(layout::GAP)
        .border_t_1()
        .border_color(cx.theme().border)
        .child(
            h_flex()
                .gap(layout::GAP)
                .child(
                    div()
                        .min_w_0()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .when(step.has_failed(), |line| {
                    line.child(failure(cx)).child(
                        div()
                            .text_color(cx.theme().danger)
                            .child(words.get(Text::StepFailed)),
                    )
                }),
        )
        .when(!step.input().is_empty(), |card| {
            card.child(wrapped_source(part(id, "input"), step.input(), cx))
        })
        .children(
            step.result()
                .map(|result| result_card(result, id, words, cx)),
        )
        .into_any_element()
}

fn result_card(result: &StepResult, id: &SharedString, words: &Words, cx: &App) -> AnyElement {
    let parts = Some(&result.text).filter(|text| !text.is_empty());
    let parts: Vec<_> = parts.into_iter().chain(&result.files).cloned().collect();
    let text = parts.join("\n");
    let label = format!("{}: {text}", words.get(Text::Result));
    let quiet = cx.theme().muted_foreground;
    labelled(part(id, "result"), Role::Group, label.into())
        .w_full()
        .text_color(quiet)
        .when(!text.is_empty(), |card| {
            card.child(wrapped_source(part(id, "result-text"), &text, cx))
        })
        .when(result.truncated, |card| {
            card.child(
                div()
                    .text_size(layout::SMALL_TEXT)
                    .child(words.get(Text::OnlyPartShown)),
            )
        })
        .into_any_element()
}

fn wrapped_source(id: ElementId, text: &str, cx: &App) -> Div {
    div()
        .w_full()
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(layout::LAST_MESSAGE_TEXT)
        .child(SelectableText::new(id, on_screen(text)).in_paint_order())
}

pub fn failure(cx: &App) -> Icon {
    Icon::new(IconName::TriangleAlert)
        .small()
        .flex_none()
        .text_color(cx.theme().danger)
}

fn part(id: &SharedString, name: &str) -> ElementId {
    ElementId::Name(format!("{id}-{name}").into())
}

fn on_screen(text: &str) -> SharedString {
    text.replace('\t', TAB).into()
}

fn prose_style(cx: &App) -> TextViewStyle {
    TextViewStyle {
        paragraph_gap: layout::PARAGRAPH_GAP,
        inline_code: HighlightStyle {
            background_color: Some(theme::color(Token::SurfaceInset, cx)),
            ..HighlightStyle::default()
        },
        ..TextViewStyle::default()
    }
}

fn table_style(cx: &App) -> TextViewStyle {
    let mut table = StyleRefinement::default()
        .border_0()
        .rounded_none()
        .bg(transparent_black());
    table.overflow.x = Some(Overflow::Scroll);
    TextViewStyle {
        table,
        table_head: StyleRefinement::default()
            .bg(transparent_black())
            .text_color(cx.theme().foreground)
            .font_weight(FontWeight::SEMIBOLD),
        table_cell: StyleRefinement::default()
            .border_color(transparent_black())
            .pl_0()
            .pr(layout::WIDE_GAP)
            .py(layout::TABLE_CELL_TOP),
        ..prose_style(cx)
    }
}
