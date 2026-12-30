use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::base::SelectableText;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::text::{
    MarkdownExtensions, RangeHighlight, RenderedText, TextView, TextViewState, TextViewStyle,
};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, DismissEvent, Div, ElementId, Entity, FocusHandle, FollowMode,
    FontWeight, HighlightStyle, ListAlignment, ListOffset, ListState, Overflow, Pixels, Role,
    SharedString, StyleRefinement, Subscription, Window, combine_highlights, div, list, px,
    transparent_black,
};
use jiff::ZonedDateTime;
use purrdr_desktop_core::{
    Action, Away, ChatKey, Code, Conversation, ConversationPhase, ConversationSearch, Desktop,
    FileKind, Hit, HitPlace, HostPath, HostPicture, HostStatus, NotReloaded, Outgoing, Place, Row,
    RowContent, RowId, State, StepResult, Steps, Text, TextSize, Token, ToolStep, Typed, UserSaid,
    ViewAct, Viewer, images, opens_outside, path_in_link, told_moment, without_path_links,
};

use crate::composer::Composer;
use crate::controls::{ButtonLook as _, edged};
use crate::file_card::file_card;
use crate::find_bar::{self, Mark, find_bar, marks, nothing_found};
use crate::host_status::{moment_in_a_sentence, told};
use crate::keys::{CloseFinding, FindBefore};
use crate::new_chat_view::mode_told;
use crate::outgoing_view::outgoing;
use crate::parts::{
    Command, CopyButton, CopyLook, UPDATE, Words, explained, labelled, note, notices, try_again,
};
use crate::picture_card::{OnPicture, PictureAct, agent_picture, my_picture, outside_picture};
use crate::picture_viewer::PictureViewer;
use crate::pictures::{HasPictures, Pictures};
use crate::request_view::RequestView;
use crate::system::habits;
use crate::{app, layout, theme};

const PARSED_AT_ONCE: usize = 4096;
const NEAR_THE_START: usize = 8;
const TAB: &str = "    ";
const DRAWN_PICTURE: (u32, u32) = (660, 340);

struct Kept {
    row: Arc<Row>,
    state: Entity<TextViewState>,
    marked: Option<(RenderedText, String, Option<usize>)>,
    #[expect(dead_code)]
    observed: Subscription,
}

struct StepsLook<'a> {
    viewer: &'a Viewer,
    words: &'a Words,
    size: TextSize,
    finding: Option<&'a ConversationSearch>,
}

pub struct ConversationView {
    desktop: Entity<Desktop>,
    viewer: Viewer,
    focus: FocusHandle,
    composer: Entity<Composer>,
    chat: Option<ChatKey>,
    rows: Arc<Vec<Arc<Row>>>,
    outgoing: Vec<Outgoing>,
    list: ListState,
    long: HashMap<RowId, Kept>,
    text_size: TextSize,
    pictures: Pictures,
    viewer_of_pictures: Option<(Entity<PictureViewer>, [Subscription; 1])>,
    told_files: HashMap<RowId, HostPath>,
    looked_for: Entity<InputState>,
    hit: (Option<Hit>, usize),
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
        let looked_for = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe_in(
            &looked_for,
            window,
            |this, input, event, _, cx| match event {
                InputEvent::Change => {
                    let text = Typed::new(input.read(cx).value().to_string());
                    app::act_later(&this.viewer, ViewAct::FindText(text), cx);
                }
                InputEvent::PressEnter { shift: false, .. } => {
                    app::act_later(&this.viewer, ViewAct::FindNext, cx);
                }
                _ => {}
            },
        )
        .detach();
        let text_size = desktop.read(cx).state().text_size;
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
            text_size,
            pictures: Pictures::up_to(DRAWN_PICTURE.0, DRAWN_PICTURE.1),
            viewer_of_pictures: None,
            told_files: HashMap::new(),
            looked_for,
            hit: (None, 0),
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
        let hit = conversation.looked_at();
        let hit_row = hit.0.as_ref().filter(|_| hit != self.hit);
        let hit_row = hit_row.and_then(|hit| conversation.position(&hit.row));
        let text_size = state.text_size;
        let mut forgets = false;
        if chat != self.chat || self.rows.is_empty() || rows.is_empty() {
            self.list = Self::following_list(count(&rows, &outgoing), cx);
            self.long.clear();
            if chat != self.chat {
                self.told_files.clear();
                self.viewer_of_pictures = None;
                forgets = true;
            }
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
        self.hit = hit;
        if self.text_size != text_size {
            self.text_size = text_size;
            self.list.remeasure();
        }
        if let Some(row) = hit_row {
            self.show_row(row);
        }
        if forgets {
            self.pictures.clear(cx);
        }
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

    fn show_row(&self, row: usize) {
        let shown = self.list.bounds_for_item(row);
        let view = self.list.viewport_bounds();
        let is_in_view =
            shown.is_some_and(|shown| shown.top() >= view.top() && shown.bottom() <= view.bottom());
        if !is_in_view {
            self.go_to(row, px(0.));
        }
    }

    pub fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = Typed::new(self.looked_for.read(cx).value().to_string());
        app::act_later(&self.viewer, ViewAct::Find, cx);
        app::act_later(&self.viewer, ViewAct::FindText(text), cx);
        self.looked_for.update(cx, |input, cx| {
            input.focus(window, cx);
            let end = input.value().len();
            input.set_selected_range(0..end, cx);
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
        let finding = conversation.finding().cloned();
        let finding = finding.as_ref();
        let size = state.text_size;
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
            RowContent::User(said) => {
                let marks = marks(&on_screen(&said.text), finding, &row.id, HitPlace::Text);
                let has_words = said.images > 0 || !said.files.is_empty() || !said.text.is_empty();
                let bubble = has_words.then(|| mine(said, &id, &words, size, &marks, cx));
                let pictures = self.pictures(&said.pictures, &row.id, true, cx);
                v_flex()
                    .min_w_0()
                    .max_w(layout::SAID_WIDTH)
                    .items_end()
                    .gap(layout::GAP)
                    .children(pictures)
                    .children(bubble)
                    .into_any_element()
            }
            RowContent::Prose(text) => {
                let view = self.prose(&row, text, &id, finding, cx);
                let label = format!("{agent}: {}", without_path_links(text.trim()));
                let said = bubble(&id, label, Token::BubbleAgent, Token::OnBubbleAgent, cx)
                    .text_size(sized(layout::BODY_TEXT, size))
                    .child(view.style(prose_style(cx)));
                self.with_told_file(&row.id, &id, said.into_any_element(), &words, cx)
            }
            RowContent::Code(code) => {
                let marks = marks(&code.shown, finding, &row.id, HitPlace::Text);
                code_card(code, &id, &words, size, &marks, cx)
            }
            RowContent::Table(text) => {
                let view = self.prose(&row, text, &id, finding, cx);
                let table = labelled(id.clone(), Role::Table, words.get(Text::Table).into())
                    .w(layout::SAID_WIDTH)
                    .text_size(sized(layout::BODY_TEXT, size))
                    .child(view.style(table_style(cx)));
                self.with_told_file(&row.id, &id, table.into_any_element(), &words, cx)
            }
            RowContent::Pictures(pictures) => self
                .pictures(pictures, &row.id, false, cx)
                .map_or_else(|| div().into_any_element(), IntoElement::into_any_element),
            RowContent::OutsidePicture(picture) => outside_picture(&id, picture, &words, cx),
            RowContent::Files(files) => {
                let files = files.iter().enumerate();
                let files = files.filter_map(|(place, path)| {
                    let id = SharedString::from(format!("{id}-{place}"));
                    self.file(path, &id, &words, cx)
                });
                let files = files.collect::<Vec<_>>();
                v_flex()
                    .w(layout::SAID_WIDTH)
                    .gap(layout::GAP)
                    .children(files)
                    .into_any_element()
            }
            RowContent::Steps(steps) => {
                let look = StepsLook {
                    viewer: &self.viewer,
                    words: &words,
                    size,
                    finding,
                };
                steps_card(steps, &row.id, &id, &look, cx)
            }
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
            outgoing(chat, &self.outgoing, &words, state.text_size, cx)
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
        finding: Option<&ConversationSearch>,
        cx: &mut Context<Self>,
    ) -> TextView {
        let has_hits = finding.is_some_and(|finding| finding.is_in(&row.id));
        let is_kept = has_hits || self.long.contains_key(&row.id);
        let view = if text.len() <= PARSED_AT_ONCE && !is_kept {
            TextView::markdown(part(id, "text"), text.to_owned())
        } else {
            let kept = self.long.entry(row.id.clone()).or_insert_with(|| {
                let state = cx.new(|cx| TextViewState::markdown(text, cx));
                Kept {
                    row: row.clone(),
                    observed: cx.observe(&state, |_, _, cx| cx.notify()),
                    marked: None,
                    state,
                }
            });
            if kept.row != *row {
                kept.row = row.clone();
                kept.state.update(cx, |state, cx| state.set_text(text, cx));
            }
            kept.mark(finding, cx);
            TextView::new(&kept.state)
        };
        let (host, told) = (self.chat.clone(), row.id.clone());
        let this = cx.weak_entity();
        view.selectable(true)
            .markdown_extensions(MarkdownExtensions::default().raw_html(false))
            .link(|link, _| {
                let opens = opens_outside(&link.url) || path_in_link(&link.url).is_some();
                opens.then(|| link.clone())
            })
            .link_tooltip(|link, window, cx| {
                let told = path_in_link(link).map_or_else(|| link.clone(), SharedString::from);
                Tooltip::new(told).build(window, cx)
            })
            .on_link_click(move |link, _, _, cx| {
                if let (Some(path), Some(chat)) = (path_in_link(link), &host) {
                    let file = HostPath::new(chat.host(), path);
                    this.update(cx, |this, cx| this.tell_about(&told, file, cx))
                        .ok();
                } else if opens_outside(link) {
                    cx.open_url(link);
                }
            })
    }

    fn tell_about(&mut self, row: &RowId, file: HostPath, cx: &mut Context<Self>) {
        if self.told_files.get(row) == Some(&file) {
            self.told_files.remove(row);
        } else {
            self.told_files.insert(row.clone(), file);
        }
        if let Some(place) = self.rows.iter().position(|known| known.id == *row) {
            self.list.remeasure_items(place..place + 1);
        }
        cx.notify();
    }

    fn with_told_file(
        &mut self,
        row: &RowId,
        id: &SharedString,
        said: AnyElement,
        words: &Words,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(file) = self.told_files.get(row).cloned() else {
            return said;
        };
        let id = SharedString::from(format!("{id}-told"));
        let told = if file.kind() == FileKind::Picture {
            let picture = HostPicture {
                path: file.path().to_owned(),
                told: String::new(),
            };
            let look = self.look_at(&file, cx);
            let on = self.on_picture(vec![picture.clone()], cx);
            agent_picture(&id, &picture, &file, &look, &on, words, cx)
        } else {
            let known = self.desktop.read(cx).state().file(&file).cloned();
            file_card(&id, &file, known.as_ref(), words, cx)
        };
        v_flex()
            .flex_1()
            .min_w_0()
            .items_start()
            .gap(layout::GAP)
            .child(said)
            .child(div().w(layout::SAID_WIDTH).child(told))
            .into_any_element()
    }

    fn file(
        &self,
        path: &str,
        id: &SharedString,
        words: &Words,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let file = HostPath::new(self.chat.as_ref()?.host(), path);
        let known = self.desktop.read(cx).state().file(&file).cloned();
        Some(file_card(id, &file, known.as_ref(), words, cx))
    }

    fn look_at(&mut self, file: &HostPath, cx: &mut Context<Self>) -> crate::pictures::Look {
        let known = self.desktop.read(cx).state().file(file).cloned();
        self.pictures.look(file, known.as_ref(), cx)
    }

    fn on_picture(&self, beside: Vec<HostPicture>, cx: &Context<Self>) -> OnPicture {
        let this = cx.weak_entity();
        Rc::new(move |file, act, window, cx| {
            this.update(cx, |this, cx| match act {
                PictureAct::View => this.view_picture(file, beside.clone(), window, cx),
                PictureAct::TryAgain => {
                    this.pictures.try_again(file, cx);
                    cx.notify();
                }
            })
            .ok();
        })
    }

    fn view_picture(
        &mut self,
        file: &HostPath,
        beside: Vec<HostPicture>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = beside.iter().position(|shown| shown.path == file.path());
        let Some((at, chat)) = at.zip(self.chat.clone()) else {
            return;
        };
        let (desktop, host) = (self.desktop.clone(), chat.host().clone());
        let before = window.focused(cx);
        let viewer = cx.new(|cx| PictureViewer::new(desktop, host, beside, at, window, cx));
        let closed = cx.subscribe_in(
            &viewer,
            window,
            move |this, _, _: &DismissEvent, window, cx| {
                this.viewer_of_pictures = None;
                if let Some(before) = &before {
                    before.focus(window, cx);
                }
                cx.notify();
            },
        );
        self.viewer_of_pictures = Some((viewer, [closed]));
        cx.notify();
    }

    fn pictures(
        &mut self,
        pictures: &[HostPicture],
        row: &RowId,
        is_mine: bool,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let host = self.chat.as_ref()?.host().clone();
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let conversation = &state.view(&self.viewer)?.conversation;
        let beside = conversation.pictures_beside(row);
        let on = self.on_picture(beside.into_iter().cloned().collect(), cx);
        let mut shown = Vec::new();
        for (place, picture) in pictures.iter().enumerate() {
            let id = SharedString::from(format!("{}-{place}", row.as_str()));
            let file = HostPath::new(&host, picture.path.clone());
            let look = self.look_at(&file, cx);
            let draw = if is_mine { my_picture } else { agent_picture };
            shown.push(draw(&id, picture, &file, &look, &on, &words, cx));
        }
        (!shown.is_empty()).then(|| {
            h_flex()
                .min_w_0()
                .flex_wrap()
                .items_start()
                .gap(layout::GAP)
                .when(is_mine, |line| line.justify_end())
                .children(shown)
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

    fn find_bar(
        &self,
        finding: &ConversationSearch,
        words: &Words,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let (before, leaves) = (self.viewer.clone(), self.viewer.clone());
        let state = self.desktop.read(cx).state();
        let chat = state.chat_in(&self.viewer);
        let is_connected = chat.is_some_and(|chat| {
            let mut hosts = state.hosts.iter();
            hosts.any(|host| host.id == *chat.key.host() && host.status == HostStatus::Connected)
        });
        find_bar(
            finding,
            &self.looked_for,
            &self.viewer,
            is_connected,
            words,
            cx,
        )
        .key_context(find_bar::CONTEXT)
        .on_action(move |_: &FindBefore, _, cx| {
            app::act_later(&before, ViewAct::FindPrevious, cx);
        })
        .on_action(move |_: &CloseFinding, window, cx| {
            app::leave_finding(&leaves, window, cx);
        })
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
        };
        let page = v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .text_center()
            .gap(layout::GUIDE_GAP)
            .px(layout::PAGE_INSET)
            .child(note(words.get(text), cx))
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

impl HasPictures for ConversationView {
    fn pictures(&mut self) -> &mut Pictures {
        &mut self.pictures
    }
}

impl Kept {
    fn mark(&mut self, finding: Option<&ConversationSearch>, cx: &mut App) {
        let text = self.state.read(cx).rendered_text();
        let looked_for = finding.map_or("", ConversationSearch::text);
        let marks = marks(text.as_str(), finding, &self.row.id, HitPlace::Text);
        let current = marks.iter().position(|mark| mark.is_current);
        let marked = (text, looked_for.to_owned(), current);
        if self.marked.as_ref() == Some(&marked) || self.marked.is_none() && looked_for.is_empty() {
            return;
        }
        let moved = self
            .marked
            .as_ref()
            .is_none_or(|(_, before, at)| *before != marked.1 || *at != current);
        self.state.update(cx, |state, cx| {
            let colored = marks.iter().map(|mark| {
                let (fill, text) = mark.colors(false, cx);
                RangeHighlight::new(mark.range.clone(), fill).with_foreground(text)
            });
            let colored: Vec<_> = colored.collect();
            state.set_range_highlights(colored, cx).ok();
            if let Some(current) = current.filter(|_| moved) {
                state.reveal_range(marks[current].range.clone(), cx).ok();
            }
        });
        self.marked = Some(marked);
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
        let finding = view.and_then(|view| view.conversation.finding());
        let nothing_found = finding.and_then(|finding| nothing_found(finding, &words, cx));
        let loading_older = loading_older && !self.rows.is_empty() && finding.is_none();
        let mode_not_applied = (self.viewer == Viewer::Main)
            .then(|| mode_not_applied(&state, &words, cx))
            .flatten();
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
            .children(finding.map(|finding| self.find_bar(finding, &words, cx)))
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
                    })
                    .children(nothing_found),
            )
            .child(self.request.clone())
            .child(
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
            .children(
                self.viewer_of_pictures
                    .as_ref()
                    .map(|(viewer, _)| viewer.clone()),
            )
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
    let host = state.chat_in(viewer)?.key.host();
    let host = state.hosts.iter().find(|known| known.id == *host)?;
    let told = told(host);
    let conversation = &state.view(viewer)?.conversation;
    if let (HostStatus::Connected, Some(kept)) = (host.status, conversation.not_reloaded) {
        return Some(not_reloaded(kept, viewer, words, cx));
    }
    let (text, waits) = match host.status {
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
    let banner = stripe(words.get(text).into(), cx)
        .text_color(color)
        .child(Icon::new(icon).small().flex_none())
        .child(div().min_w_0().child(words.get(text)))
        .children(
            told.can_retry
                .then(|| try_again("retry-chat-host", host, words, cx)),
        );
    Some(banner.into_any_element())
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

pub fn mine(
    said: &UserSaid,
    id: &SharedString,
    words: &Words,
    size: TextSize,
    marks: &[Mark],
    cx: &App,
) -> AnyElement {
    let attached = (said.images > 0).then(|| images(said.images, words.0));
    let attached: Vec<_> = attached.into_iter().chain(said.files.clone()).collect();
    let parts = Some(&said.text).filter(|text| !text.is_empty());
    let label = parts.into_iter().chain(&attached).cloned();
    let label = label.collect::<Vec<_>>().join(", ");
    let label = format!("{}: {label}", words.get(Text::You));
    let selection = theme::color(Token::OnBubbleUser, cx).opacity(0.25);
    let text = marked(
        SelectableText::new(part(id, "text"), on_screen(&said.text)),
        Vec::new(),
        marks,
        true,
        cx,
    );
    bubble(id, label, Token::BubbleUser, Token::OnBubbleUser, cx)
        .text_size(sized(layout::BODY_TEXT, size))
        .when(!said.text.is_empty(), |bubble| {
            bubble.child(text.in_paint_order().selection_color(selection))
        })
        .children(
            attached
                .into_iter()
                .map(|name| div().text_size(layout::SMALL_TEXT).child(name)),
        )
        .into_any_element()
}

fn sized(text: Pixels, size: TextSize) -> Pixels {
    text * (f32::from(size.percent()) / 100.)
}

fn marked(
    text: SelectableText,
    colors: Vec<(Range<usize>, HighlightStyle)>,
    marks: &[Mark],
    is_mine: bool,
    cx: &App,
) -> SelectableText {
    let current = marks.iter().find(|mark| mark.is_current);
    let marks = marks.iter().map(|mark| mark.style(is_mine, cx));
    let text = text.highlights(combine_highlights(colors, marks));
    match current {
        Some(current) => text.reveal_range(current.range.clone()),
        None => text,
    }
}

fn code_card(
    code: &Code,
    id: &SharedString,
    words: &Words,
    size: TextSize,
    marks: &[Mark],
    cx: &App,
) -> AnyElement {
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
    let source = SelectableText::new(part(id, "text"), code.shown.clone()).in_paint_order();
    let source = marked(source, colors.collect(), marks, false, cx);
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
        .child(source_text(id, source, size, cx))
        .into_any_element()
}

fn source_text(id: &SharedString, text: SelectableText, size: TextSize, cx: &App) -> AnyElement {
    div()
        .id(part(id, "source"))
        .w_full()
        .overflow_x_scroll()
        .restrict_scroll_to_axis()
        .whitespace_nowrap()
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(sized(layout::LAST_MESSAGE_TEXT, size))
        .child(text)
        .into_any_element()
}

fn steps_card(
    steps: &Steps,
    row: &RowId,
    id: &SharedString,
    look: &StepsLook,
    cx: &App,
) -> AnyElement {
    let words = look.words;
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
    let (row, viewer) = (row.clone(), look.viewer.clone());
    let header = Button::new(part(id, "toggle"))
        .ghost()
        .w_full()
        .h(sized(layout::STEPS_HEIGHT, look.size))
        .accessibility_label(label)
        .aria_expanded(steps.unfolded)
        .child(
            h_flex()
                .w_full()
                .gap(layout::GAP)
                .child(Icon::new(icon).small().text_color(quiet))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(sized(layout::BODY_TEXT, look.size))
                        .child(summary),
                )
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
            step_card(step, &id, look, cx)
        }))
        .into_any_element()
}

fn step_card(step: &ToolStep, id: &SharedString, look: &StepsLook, cx: &App) -> AnyElement {
    let words = look.words;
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
                .text_size(sized(layout::BODY_TEXT, look.size))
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
            card.child({
                let place = HitPlace::Input;
                wrapped_source(
                    part(id, "input"),
                    step.input(),
                    (step.id(), place),
                    look,
                    cx,
                )
            })
        })
        .children(
            step.result()
                .map(|result| result_card(result, step.id(), id, look, cx)),
        )
        .into_any_element()
}

fn result_card(
    result: &StepResult,
    step: &RowId,
    id: &SharedString,
    look: &StepsLook,
    cx: &App,
) -> AnyElement {
    let words = look.words;
    let text = result.told();
    let label = format!("{}: {text}", words.get(Text::Result));
    let quiet = cx.theme().muted_foreground;
    labelled(part(id, "result"), Role::Group, label.into())
        .w_full()
        .text_color(quiet)
        .when(!text.is_empty(), |card| {
            card.child({
                let place = (step, HitPlace::Result);
                wrapped_source(part(id, "result-text"), &text, place, look, cx)
            })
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

fn wrapped_source(
    id: ElementId,
    text: &str,
    (step, place): (&RowId, HitPlace),
    look: &StepsLook,
    cx: &App,
) -> Div {
    let text = on_screen(text);
    let marks = marks(&text, look.finding, step, place);
    let text = SelectableText::new(id, text).in_paint_order();
    div()
        .w_full()
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(sized(layout::LAST_MESSAGE_TEXT, look.size))
        .child(marked(text, Vec::new(), &marks, false, cx))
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
