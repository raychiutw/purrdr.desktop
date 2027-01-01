use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::{SelectableText, TestSupportExt as _};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::text::{
    CaretAffinity, MarkdownExtensions, RangeHighlight, RenderedText, TextView, TextViewState,
    TextViewStyle,
};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, BorderStyle, Bounds, ClipboardItem, ContentMask, Context, DismissEvent, Div,
    ElementId, Entity, FocusHandle, FollowMode, FontWeight, HighlightStyle, Hsla, KeyContext,
    ListAlignment, ListOffset, ListState, Overflow, Pixels, Role, SharedString, StyleRefinement,
    StyledText, Subscription, Window, canvas, combine_highlights, div, img, list, outline, px,
    transparent_black,
};
use jiff::{Timestamp, ZonedDateTime};
use purrdr_desktop_core::{
    AgentLetter, AgentLetters, Away, ChatKey, ChatStatus, ChatView, Code, Conversation,
    ConversationPhase, ConversationSearch, Desktop, Drawable, FileKind, FileStage, FileTrouble,
    Formula, Hit, HitPlace, Host, HostCommand, HostPath, HostPicture, HostStatus, HostTrouble,
    Language, NoOfflineCopy, Outgoing, PageAct, Place, Row, RowContent, RowId, SourceTrouble,
    State, StepResult, Steps, Stopping, Text, TextSize, Token, ToolStep, Typed, UserSaid, ViewAct,
    Viewer, WorkState, formulas_in, images, opens_outside, path_in_link, told_moment,
    told_moment_in_a_sentence, told_time, without_formula_marks, without_path_links,
};

use crate::attachments_view::takes_drops;
use crate::composer::{self, Composer};
use crate::controls::{ButtonLook as _, edged};
use crate::diagram_card::{diagram_card, failed_formula};
use crate::drawings::{DrawLook, Drawings, HasDrawings, Sharpness};
use crate::file_card::{self, Undrawable, file_card};
use crate::find_bar::{self, HitMark, find_bar, marks, nothing_found};
use crate::formulas::Formulas;
use crate::host_status::{about_herdr, told};
use crate::keys::{CloseFinding, FindAfter, FindBefore, KeepComposing};
use crate::menu::{Choice, Menu, has_context_menu};
use crate::new_chat_view::mode_told;
use crate::outgoing_view::outgoing;
use crate::page_view::{back_to_chat, middle};
use crate::parts::{
    Command, CopyButton, CopyLook, UPDATE, Words, explained, heading, labelled, note, notices,
    said_card, small_note, tries_again,
};
use crate::picture_card::{
    OnPicture, PictureAct, agent_picture, my_picture, not_kept, outside_picture,
};
use crate::picture_viewer::{PictureViewer, Shown};
use crate::pictures::{HasPictures, Look, Pictures};
use crate::quote_view::{ReplyButtons, Replying};
use crate::request_view::RequestView;
use crate::system::habits;
use crate::{app, layout, theme};

const PARSED_AT_ONCE: usize = 4096;
const NEAR_THE_START: usize = 8;
const TAB: &str = "    ";
const DRAWN_PICTURE: (u32, u32) = (660, 340);
const LARGEST_DRAWING: f32 = 2048.;

struct Kept {
    row: Arc<Row>,
    state: Entity<TextViewState>,
    marked: Option<(RenderedText, String, Option<usize>)>,
    current: Vec<usize>,
    #[expect(dead_code)]
    observed: Subscription,
}

struct StepsLook<'a> {
    source: &'a Source,
    words: &'a Words,
    size: TextSize,
    finding: Option<&'a ConversationSearch>,
}

pub struct ConversationView {
    desktop: Entity<Desktop>,
    viewer: Viewer,
    focus: FocusHandle,
    chat_parts: Option<ChatParts>,
    chat: Option<ChatKey>,
    agent: Option<String>,
    places: HashMap<String, Place>,
    rows: Arc<Vec<Arc<Row>>>,
    lacks_earlier: bool,
    outgoing: Vec<Outgoing>,
    list: ListState,
    long: HashMap<RowId, Kept>,
    text_size: TextSize,
    pictures: Pictures,
    drawings: Drawings,
    sharpness: Sharpness,
    viewer_of_pictures: Option<(Entity<PictureViewer>, [Subscription; 1])>,
    told_files: HashMap<RowId, HostPath>,
    hit: (Option<Hit>, usize),
}

struct ChatParts {
    composer: Entity<Composer>,
    looked_for: Entity<InputState>,
    request: Entity<RequestView>,
}

#[derive(Clone)]
struct Source {
    viewer: Viewer,
    is_page: bool,
    host_reads_outputs: bool,
    may_be_running: Option<bool>,
}

impl Source {
    fn of(view: &ChatView, viewer: &Viewer, is_page: bool, status: ChatStatus) -> Self {
        let is_running = match view.agent_page().filter(|_| is_page) {
            Some(page) => page.work.state == WorkState::Running,
            None => matches!(status, ChatStatus::Working | ChatStatus::NeedsYou),
        };
        Self {
            viewer: viewer.clone(),
            is_page,
            host_reads_outputs: view.host_reads_outputs,
            may_be_running: view.host_tells_running_output.then_some(is_running),
        }
    }

    fn act(&self, act: PageAct, cx: &mut App) {
        let act = match act {
            act if self.is_page => ViewAct::InPage(act),
            PageAct::LoadOlderMessages => ViewAct::LoadOlderMessages,
            PageAct::ToggleSteps(row) => ViewAct::ToggleSteps(row),
            PageAct::OpenWork(call) => ViewAct::OpenWork(call),
            PageAct::OpenOutput(row) => ViewAct::OpenOutput(row),
            PageAct::ReadAgain => ViewAct::ReloadConversation,
            PageAct::Leave => return,
        };
        app::act_later(&self.viewer, act, cx);
    }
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
        cx.subscribe_in(&looked_for, window, |this, input, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                let text = Typed::new(input.read(cx).value().to_string());
                app::act_later(&this.viewer, ViewAct::FindText(text), cx);
            }
        })
        .detach();
        let composer = cx.new(|cx| Composer::new(desktop.clone(), viewer.clone(), window, cx));
        let request =
            cx.new(|cx| RequestView::new(desktop.clone(), viewer.clone(), focus.clone(), cx));
        let chat_parts = ChatParts {
            composer,
            looked_for,
            request,
        };
        Self::with(desktop, viewer, focus, Some(chat_parts), cx)
    }

    pub fn of_an_agent(desktop: Entity<Desktop>, viewer: Viewer, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        Self::with(desktop, viewer, focus, None, cx)
    }

    fn with(
        desktop: Entity<Desktop>,
        viewer: Viewer,
        focus: FocusHandle,
        chat_parts: Option<ChatParts>,
        cx: &mut Context<Self>,
    ) -> Self {
        let text_size = desktop.read(cx).state().text_size;
        let mut this = Self {
            desktop,
            viewer,
            focus,
            chat_parts,
            chat: None,
            agent: None,
            places: HashMap::new(),
            rows: Arc::default(),
            lacks_earlier: false,
            outgoing: Vec::new(),
            list: Self::following_list(0, cx),
            long: HashMap::new(),
            text_size,
            pictures: Pictures::up_to(DRAWN_PICTURE.0, DRAWN_PICTURE.1),
            drawings: Drawings::default(),
            sharpness: Sharpness {
                scale: 1.,
                largest: LARGEST_DRAWING,
            },
            viewer_of_pictures: None,
            told_files: HashMap::new(),
            hit: (None, 0),
        };
        this.follow(cx);
        cx.observe(&this.desktop.clone(), |this, _, cx| {
            this.follow(cx);
            cx.notify();
        })
        .detach();
        this
    }

    pub fn request(&self) -> Option<&Entity<RequestView>> {
        self.chat_parts.as_ref().map(|parts| &parts.request)
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        let state = self.desktop.read(cx).state();
        let reads_only = state
            .chat_in(&self.viewer)
            .is_some_and(|chat| !chat.abilities.writes());
        if let Some(parts) = &self.chat_parts {
            if reads_only {
                return window.focus(&self.focus, cx);
            }
            parts
                .composer
                .update(cx, |composer, cx| composer.focus(window, cx));
        }
    }

    pub fn composer_input(&self, cx: &App) -> Option<Entity<TextareaState>> {
        let parts = self.chat_parts.as_ref()?;
        Some(parts.composer.read(cx).input())
    }

    pub fn find_input(&self) -> Option<Entity<InputState>> {
        Some(self.chat_parts.as_ref()?.looked_for.clone())
    }

    fn is_page(&self) -> bool {
        self.chat_parts.is_none()
    }

    fn conversation<'a>(&self, view: &'a ChatView) -> Option<&'a Conversation> {
        if self.is_page() {
            view.agent_page().map(|page| &page.conversation)
        } else {
            Some(&view.conversation)
        }
    }

    fn start_over(&mut self, count: usize, cx: &Context<Self>) {
        self.list = Self::following_list(count, cx);
        self.long.clear();
    }

    fn agent_changed(&mut self, agent: Option<String>) -> bool {
        if agent == self.agent {
            return false;
        }
        let place = self.place();
        match (self.agent.take(), place) {
            (Some(left), Some(place)) => drop(self.places.insert(left, place)),
            (Some(left), None) => drop(self.places.remove(&left)),
            (None, _) => {}
        }
        if agent.is_none() {
            self.places.clear();
        }
        self.agent = agent;
        true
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
        let agent = view.agent_page().filter(|_| self.is_page());
        let agent = agent.map(|page| page.work.call.clone());
        let is_another = self.agent_changed(agent);
        let Some(conversation) = self.conversation(view) else {
            self.rows = Arc::default();
            return;
        };
        let chat = state.chat_in(&self.viewer).map(|chat| chat.key.clone());
        let rows = match conversation.phase {
            ConversationPhase::Open => conversation.rows.clone(),
            _ => Arc::default(),
        };
        let outgoing = match conversation.phase {
            ConversationPhase::Loading => Vec::new(),
            _ if self.is_page() => Vec::new(),
            _ => view.composer.outgoing.clone(),
        };
        let has_sent = outgoing
            .last()
            .is_some_and(|last| self.outgoing.iter().all(|known| known.id != last.id));
        let kept = self.agent.as_ref().and_then(|agent| self.places.get(agent));
        let place = kept.cloned().or_else(|| conversation.place.clone());
        let hit = conversation.looked_at();
        let hit_row = hit.0.as_ref().filter(|_| hit != self.hit);
        let hit_row = hit_row.and_then(|hit| conversation.position(&hit.row));
        let text_size = state.text_size;
        let mut forgets = false;
        if chat != self.chat || is_another || self.rows.is_empty() || rows.is_empty() {
            self.start_over(count(&rows, &outgoing), cx);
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
        if conversation.lacks_earlier() != self.lacks_earlier && !rows.is_empty() {
            self.list.remeasure_items(0..1);
        }
        self.lacks_earlier = conversation.lacks_earlier();
        let is_same_chat = chat == self.chat;
        self.chat = chat;
        self.rows = rows;
        self.outgoing = outgoing;
        self.hit = hit;
        if self.text_size != text_size {
            self.text_size = text_size;
            self.drawings.call_off();
            self.list.remeasure();
        }
        if let Some(row) = hit_row {
            self.show_row(row);
        }
        if forgets {
            self.pictures.clear(cx);
            self.drawings.clear(cx);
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
        let Some(parts) = &self.chat_parts else {
            return;
        };
        let text = Typed::new(parts.looked_for.read(cx).value().to_string());
        app::act_later(&self.viewer, ViewAct::Find, cx);
        app::act_later(&self.viewer, ViewAct::FindText(text), cx);
        parts.looked_for.update(cx, |input, cx| {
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
        if self.viewer != Viewer::Main || self.is_page() {
            return;
        }
        app::left_at(chat, self.place(), cx);
    }

    fn place(&self) -> Option<Place> {
        let top = self.list.logical_scroll_top();
        let row = self.rows.get(top.item_ix);
        row.filter(|_| self.is_away_from_latest()).map(|row| Place {
            row: row.id.clone(),
            offset: top.offset_in_item.as_f32(),
        })
    }

    fn row(&mut self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let state = self.desktop.read(cx).state();
        let Some(row) = self.rows.get(index).cloned() else {
            return self.waiting(state, cx);
        };
        let Some(view) = state.view(&self.viewer) else {
            return div().into_any_element();
        };
        let Some(conversation) = self.conversation(view) else {
            return div().into_any_element();
        };
        let source = Source::of(
            view,
            &self.viewer,
            self.is_page(),
            status_in(state, &self.viewer),
        );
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
            source.act(PageAct::LoadOlderMessages, cx);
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
                let others = self.files(
                    &said.undrawable_pictures,
                    Some(Undrawable::default()),
                    &id,
                    &words,
                    cx,
                );
                v_flex()
                    .min_w_0()
                    .max_w(layout::SAID_WIDTH)
                    .items_end()
                    .gap(layout::GAP)
                    .children(pictures)
                    .children(others)
                    .children(bubble)
                    .into_any_element()
            }
            RowContent::Prose(text) => {
                let view = self.prose(&row, text, &id, finding, cx);
                let label = without_path_links(text.trim());
                let label = format!("{agent}: {}", without_formula_marks(&label));
                let said = bubble(&id, label, Token::BubbleAgent, Token::OnBubbleAgent, cx)
                    .text_size(sized(layout::BODY_TEXT, size))
                    .relative()
                    .child(view.style(prose_style(cx)))
                    .children(self.current_edge(&row.id));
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
                    .relative()
                    .child(view.style(table_style(cx)))
                    .children(self.current_edge(&row.id));
                self.with_told_file(&row.id, &id, table.into_any_element(), &words, cx)
            }
            RowContent::Diagram(source) => {
                let marks = marks(&on_screen(source), finding, &row.id, HitPlace::Text);
                self.diagram(source, &row.id, &id, &words, &marks, cx)
            }
            RowContent::Formula(formula) => {
                let marks = marks(&formula.written(), finding, &row.id, HitPlace::Text);
                self.formula(formula, &row.id, &id, &words, &marks, cx)
            }
            RowContent::Pictures(pictures) => self
                .pictures(pictures, &row.id, false, cx)
                .map_or_else(|| div().into_any_element(), IntoElement::into_any_element),
            RowContent::OutsidePicture(picture) => {
                let marks = marks(&picture.told, finding, &row.id, HitPlace::Text);
                outside_picture(&id, picture, &marks, &words, cx)
            }
            RowContent::UndrawablePicture(picture) => {
                let card = self.chat.as_ref().map(|chat| {
                    let file = HostPath::new(chat.host(), picture.path.clone());
                    self.draw_file(&id, &file, Some(picture.into()), &words, cx)
                });
                div()
                    .w(layout::SAID_WIDTH)
                    .children(card)
                    .into_any_element()
            }
            RowContent::Files(files) => self
                .files(files, None, &id, &words, cx)
                .map_or_else(|| div().into_any_element(), IntoElement::into_any_element),
            RowContent::Quiet => nothing_to_report(&id, &words, cx),
            RowContent::AgentLetters(letters) => {
                let look = StepsLook {
                    source: &source,
                    words: &words,
                    size,
                    finding,
                };
                letters_card(letters, &row.id, &id, &look, cx)
            }
            RowContent::Steps(steps) => {
                let look = StepsLook {
                    source: &source,
                    words: &words,
                    size,
                    finding,
                };
                steps_card(steps, &row.id, &id, &look, cx)
            }
            RowContent::HostCommand(ran) => {
                let is_last = index + 1 == self.rows.len();
                let state = self.desktop.read(cx).state();
                let view = state
                    .view(&self.viewer)
                    .filter(|_| is_last && !source.is_page);
                let runs_for = view.and_then(|view| view.host_command_runs_for);
                let stop = runs_for.and_then(|_| self.stop_host_command(&id, &words, cx));
                let look = StepsLook {
                    source: &source,
                    words: &words,
                    size,
                    finding,
                };
                host_command(ran, &row.id, (runs_for, stop), &id, &look, cx)
            }
        };
        let is_mine = matches!(row.content, RowContent::User(_));
        let has_text = !matches!(&row.content, RowContent::User(said) if said.text.is_empty());
        let copy = (starts && has_text).then(|| self.copy_message(&row.id, &id, &words));
        let is_said = row.content.is_said();
        let replying = Replying::to(&row.id, &self.viewer, &self.desktop, cx.entity(), cx);
        let replying = replying.filter(|_| is_said && !source.is_page);
        let reply = replying.clone().filter(|it| starts && it.can_reply);
        let reply = reply.map(|it| ReplyButtons::new(&id, it, &words));
        let line = h_flex()
            .id(part(&id, "line"))
            .group("message")
            .w_full()
            .max_w(layout::CONVERSATION_WIDTH)
            .items_start()
            .gap(layout::GAP)
            .when(is_mine, |line| line.justify_end().children(copy.clone()))
            .child(shown)
            .when(!is_mine, |line| line.children(copy).children(reply));
        let line = match replying {
            Some(replying) => has_context_menu(line, move |w, cx| replying.menu(&words, w, cx), cx),
            None => line.into_any_element(),
        };
        let line = h_flex()
            .w_full()
            .justify_center()
            .px(layout::PAGE_INSET)
            .pt(layout::MESSAGE_GAP)
            .child(line);
        if index > 0 || !self.lacks_earlier {
            return line.into_any_element();
        }
        v_flex()
            .w_full()
            .child(earlier_not_kept(&words, cx))
            .child(line)
            .into_any_element()
    }

    fn stop_host_command(&self, id: &SharedString, words: &Words, cx: &App) -> Option<Button> {
        let state = self.desktop.read(cx).state();
        let composer = &state.view(&self.viewer)?.composer;
        if composer.blocked.is_some() {
            return None;
        }
        let stop = composer::stops(state.chat_in(&self.viewer)?, words);
        let button = Button::new(part(id, "stop"))
            .plain(cx)
            .label(words.get(Text::Stop))
            .disabled(composer.stopping == Stopping::Asking)
            .on_click(move |_, window, cx| stop(window, cx));
        Some(button)
    }

    fn waiting(&self, state: &State, cx: &App) -> AnyElement {
        let shown = self.chat.as_ref().map(|chat| {
            let words = Words(state.language);
            outgoing(chat, &self.outgoing, state, &self.viewer, &words, cx)
        });
        h_flex()
            .w_full()
            .justify_center()
            .px(layout::PAGE_INSET)
            .pt(layout::MESSAGE_GAP)
            .children(shown)
            .into_any_element()
    }

    fn current_edge(&self, row: &RowId) -> Option<impl IntoElement + use<>> {
        let kept = self.long.get(row)?;
        let (state, current) = (kept.state.clone(), kept.current.clone());
        (!current.is_empty()).then(|| {
            let paint = move |_, (), window: &mut Window, cx: &mut App| {
                let state = state.read(cx);
                let (shown, lines) = (state.bounds(), lines_of(state, &current));
                let edges = HitMark::edges(cx);
                let mask = ContentMask {
                    bounds: shown.dilate(layout::HIT_EDGE_REACH),
                };
                window.with_content_mask(Some(mask), |window| {
                    for line in lines {
                        for (away, width, color) in edges {
                            let edge = outline(line.dilate(away), color, BorderStyle::Solid);
                            window.paint_quad(edge.border_widths(width).corner_radii(away));
                        }
                    }
                });
            };
            canvas(|_, _, _| {}, paint).absolute().size_0()
        })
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
                    current: Vec::new(),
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
        let mut shown = Vec::new();
        for formula in formulas_in(text) {
            let what = Drawable::Formula(formula.clone());
            if let DrawLook::Drawn(drawn) = self.draw(&what, &row.id, cx)
                && drawn.size.width <= self.text_size_now() * layout::WIDEST_IN_LINE
            {
                shown.push((formula, drawn));
            }
        }
        let extensions = MarkdownExtensions::default().raw_html(false);
        let (host, told) = (self.chat.clone(), row.id.clone());
        let this = cx.weak_entity();
        view.selectable(true)
            .markdown_extensions(extensions.plugin(Formulas(shown)))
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

    fn text_size_now(&self) -> Pixels {
        sized(layout::BODY_TEXT, self.text_size)
    }

    fn draw(&mut self, what: &Drawable, row: &RowId, cx: &mut Context<Self>) -> DrawLook {
        let (size, sharpness) = (self.text_size, self.sharpness);
        self.drawings.look(what, Some(row), size, sharpness, cx)
    }

    fn diagram(
        &mut self,
        source: &str,
        row: &RowId,
        id: &SharedString,
        words: &Words,
        marks: &[HitMark],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let diagram = Drawable::Diagram(source.to_owned());
        let look = self.draw(&diagram, row, cx);
        let shows_source = matches!(look, DrawLook::Failed(_)) || !marks.is_empty();
        let source = shows_source.then(|| self.source_of(on_screen(source), id, marks, cx));
        let this = cx.weak_entity();
        let enlarged = diagram.clone();
        let enlarge = Rc::new(move |window: &mut Window, cx: &mut App| {
            let shown = Shown::Diagram(enlarged.clone());
            this.update(cx, |this, cx| this.view_large(shown, window, cx))
                .ok();
        });
        diagram_card(id, &diagram, &look, source, enlarge, words, cx)
    }

    fn formula(
        &mut self,
        formula: &Formula,
        row: &RowId,
        id: &SharedString,
        words: &Words,
        marks: &[HitMark],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let what = Drawable::Formula(formula.clone());
        let look = self.draw(&what, row, cx);
        let source =
            |marks: &[HitMark], cx: &App| self.source_of(formula.written().into(), id, marks, cx);
        let shown = match look {
            DrawLook::Failed(trouble) => {
                return failed_formula(id, &what, trouble, source(marks, cx), words, cx);
            }
            DrawLook::Drawing => source(marks, cx),
            DrawLook::Drawn(_) if !marks.is_empty() => source(marks, cx),
            DrawLook::Drawn(drawn) => img(drawn.picture.clone())
                .flex_none()
                .w(drawn.size.width)
                .h(drawn.size.height)
                .into_any_element(),
        };
        let label = format!("{}: {}", words.get(Text::Formula), formula.source);
        let copied = formula.source.clone();
        labelled(id.clone(), Role::Group, label.into())
            .flex()
            .items_center()
            .w(layout::SAID_WIDTH)
            .gap(layout::GAP)
            .child(
                div()
                    .id(part(id, "formula"))
                    .flex_1()
                    .min_w_0()
                    .overflow_x_scroll()
                    .restrict_scroll_to_axis()
                    .child(
                        h_flex()
                            .min_w_full()
                            .flex_none()
                            .justify_center()
                            .child(shown),
                    ),
            )
            .child(CopyButton::new(
                part(id, "copy-source"),
                Text::CopySource,
                CopyLook::OnHover,
                words,
                move |_| Some(copied.clone()),
            ))
            .into_any_element()
    }

    fn source_of(
        &self,
        source: SharedString,
        id: &SharedString,
        marks: &[HitMark],
        cx: &App,
    ) -> AnyElement {
        let text = SelectableText::new(part(id, "text"), source).in_paint_order();
        let text = marked(text, Vec::new(), marks, false, cx);
        source_text(id, text, self.text_size, cx)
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
                source: None,
            };
            let on = self.on_picture(vec![picture.clone()], cx);
            self.draw_picture(&id, &picture, &file, false, &on, cx)
        } else {
            self.draw_file(&id, &file, None, words, cx)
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

    fn files(
        &self,
        paths: &[String],
        undrawable: Option<Undrawable<'_>>,
        id: &SharedString,
        words: &Words,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let host = self.chat.as_ref()?.host();
        let mut cards = Vec::new();
        for (place, path) in paths.iter().enumerate() {
            let id = SharedString::from(format!("{id}-file-{place}"));
            let file = HostPath::new(host, path.clone());
            cards.push(self.draw_file(&id, &file, undrawable, words, cx));
        }
        (!cards.is_empty()).then(|| {
            v_flex()
                .w(layout::SAID_WIDTH)
                .max_w_full()
                .gap(layout::GAP)
                .children(cards)
        })
    }

    fn draw_file(
        &self,
        id: &SharedString,
        file: &HostPath,
        undrawable: Option<Undrawable<'_>>,
        words: &Words,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let state = self.desktop.read(cx).state();
        let known = state.file(file).cloned();
        let is_told = known.as_ref().is_some_and(|known| {
            let lost = FileStage::Failed(FileTrouble::LostConnection);
            known.size.is_some() || known.stage != lost && known.stage != FileStage::Looking
        });
        if !is_told && self.shows_copy(state) {
            let name = undrawable.map_or(file.name(), |picture| picture.told);
            return not_kept(id, name, file_card::icon(file.kind()), words, cx);
        }
        file_card(id, file, undrawable, known.as_ref(), words, cx)
    }

    fn draw_picture(
        &mut self,
        id: &SharedString,
        picture: &HostPicture,
        file: &HostPath,
        is_mine: bool,
        on: &OnPicture,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let look = self.look_at(file, cx);
        let state = self.desktop.read(cx).state();
        let words = &Words(state.language);
        if matches!(look, Look::Failed(FileTrouble::LostConnection)) && self.shows_copy(state) {
            let icon = file_card::icon(FileKind::Picture);
            return not_kept(id, &picture.told, icon, words, cx);
        }
        if file.is_photo_from_a_phone() && self.pictures.is_broken(file) {
            let card = self.draw_file(id, file, Some(picture.into()), words, cx);
            return div().w_full().child(card).into_any_element();
        }
        let draw = if is_mine { my_picture } else { agent_picture };
        draw(id, picture, file, &look, on, words, cx)
    }

    fn is_away(&self, state: &State) -> bool {
        host_of(state, &self.viewer).is_some_and(|host| !host.is_reached && told(host).troubled)
    }

    fn shows_copy(&self, state: &State) -> bool {
        let view = state.view(&self.viewer);
        let conversation = view.and_then(|view| self.conversation(view));
        self.is_away(state) && conversation.is_some_and(Conversation::is_offline)
    }

    fn look_at(&mut self, file: &HostPath, cx: &mut Context<Self>) -> Look {
        let state = self.desktop.read(cx).state();
        let is_away = self.is_away(state);
        let known = state.file(file).cloned();
        match self.pictures.look(file, known.as_ref(), cx) {
            Look::Loading(_) if is_away => Look::Failed(FileTrouble::LostConnection),
            look => look,
        }
    }

    fn on_picture(&self, beside: Vec<HostPicture>, cx: &Context<Self>) -> OnPicture {
        let this = cx.weak_entity();
        Rc::new(move |file, act, window, cx| {
            this.update(cx, |this, cx| match act {
                PictureAct::View => this.view_picture(file, beside.clone(), window, cx),
                PictureAct::TryAgain => Pictures::try_again(file, cx),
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
        let shown = Shown::Pictures {
            host: chat.host().clone(),
            all: beside,
            at,
        };
        self.view_large(shown, window, cx);
    }

    fn view_large(&mut self, shown: Shown, window: &mut Window, cx: &mut Context<Self>) {
        let desktop = self.desktop.clone();
        let before = window.focused(cx);
        let viewer = cx.new(|cx| PictureViewer::new(desktop, shown, window, cx));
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
        let conversation = self.conversation(state.view(&self.viewer)?)?;
        let beside = conversation.pictures_beside(row);
        let on = self.on_picture(beside.into_iter().cloned().collect(), cx);
        let mut shown = Vec::new();
        for (place, picture) in pictures.iter().enumerate() {
            let id = SharedString::from(format!("{}-{place}", row.as_str()));
            let file = HostPath::new(&host, picture.path.clone());
            shown.push(self.draw_picture(&id, picture, &file, is_mine, &on, cx));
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
        let is_page = self.is_page();
        let text = move |cx: &App| {
            let view = desktop.read(cx).state().view(&viewer)?;
            let conversation = match is_page {
                true => &view.agent_page()?.conversation,
                false => &view.conversation,
            };
            conversation.message(&row).map(str::to_owned)
        };
        let id = part(id, "copy-message");
        CopyButton::new(id, Text::CopyMessage, CopyLook::OnHover, words, text)
    }

    fn find_bar(
        &self,
        finding: &ConversationSearch,
        words: &Words,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement> {
        let looked_for = &self.chat_parts.as_ref()?.looked_for;
        let (before, after) = (self.viewer.clone(), self.viewer.clone());
        let leaves = self.viewer.clone();
        let state = self.desktop.read(cx).state();
        let chat = state.chat_in(&self.viewer);
        let is_connected = chat.is_some_and(|chat| {
            let mut hosts = state.hosts.iter();
            hosts.any(|host| host.id == *chat.key.host() && host.status == HostStatus::Connected)
        });
        let mut context = KeyContext::default();
        context.add(find_bar::CONTEXT);
        if looked_for.read(cx).is_composing() {
            context.add("composing");
        }
        let bar = find_bar(finding, looked_for, &self.viewer, is_connected, words, cx)
            .key_context(context)
            .on_action(|_: &KeepComposing, _, _| {})
            .on_action(move |_: &FindBefore, _, cx| {
                app::act_later(&before, ViewAct::FindPrevious, cx);
            })
            .on_action(move |_: &FindAfter, _, cx| {
                app::act_later(&after, ViewAct::FindNext, cx);
            })
            .on_action(move |_: &CloseFinding, window, cx| {
                app::leave_finding(&leaves, window, cx);
            });
        Some(bar)
    }

    fn center(&self, state: &State, words: &Words, cx: &App) -> Option<AnyElement> {
        let view = state.view(&self.viewer)?;
        let conversation = self.conversation(view)?;
        let has_nothing = conversation.phase == ConversationPhase::NothingYet
            || conversation.phase == ConversationPhase::Open && self.rows.is_empty();
        if self.is_page() && has_nothing {
            return Some(nothing_from_agent(view, &self.viewer, words, cx));
        }
        if let Some(why) = conversation.no_offline_copy
            && self.outgoing.is_empty()
            && let Some(host) = host_of(state, &self.viewer)
            && told(host).troubled
        {
            return Some(without_copy(why, host, words, cx));
        }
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
            .test_support()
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

impl HasDrawings for ConversationView {
    fn drawings(&mut self) -> &mut Drawings {
        &mut self.drawings
    }

    fn has_drawn(&mut self, rows: &[RowId]) {
        for (place, row) in self.rows.iter().enumerate() {
            if rows.contains(&row.id) {
                self.list.remeasure_items(place..place + 1);
            }
        }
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
        let range = current.map(|current| marks[current].range.clone());
        self.current = range.map_or_else(Vec::new, |range| sources_of(&marked.0, range));
        self.state.update(cx, |state, cx| {
            state.set_hit_testable(current.is_some(), cx);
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sharpness.scale = window.scale_factor();
        self.pictures.starts_frame();
        self.remember_place(cx);
        let state = self.desktop.read(cx).state().clone();
        let words = Words(state.language);
        let content = match self.center(&state, &words, cx) {
            Some(center) => center,
            None => self.messages(&words, cx),
        };
        let is_page = self.is_page();
        let notices = match is_page {
            true => Vec::new(),
            false => notices(&state, &words, cx),
        };
        let view = state.view(&self.viewer);
        let conversation = view.and_then(|view| self.conversation(view));
        let loading_older = conversation.is_some_and(|conversation| conversation.loading_older);
        let banner = view.zip(conversation).and_then(|(view, conversation)| {
            let source = Source::of(view, &self.viewer, is_page, status_in(&state, &self.viewer));
            banner(&state, conversation, &source, &words, cx)
        });
        let finding = conversation.and_then(Conversation::finding);
        let nothing_found = finding.and_then(|finding| nothing_found(finding, &words, cx));
        let loading_older = loading_older && !self.rows.is_empty() && finding.is_none();
        let mode_not_applied = (self.viewer == Viewer::Main && !is_page)
            .then(|| mode_not_applied(&state, &words, cx))
            .flatten();
        let chat = state.chat_in(&self.viewer);
        let has_composer = chat.is_none_or(|chat| {
            let is_working = chat.status == ChatStatus::Working;
            chat.abilities.writes() || (chat.abilities.stops && is_working)
        });
        let near_start = self.list.logical_scroll_top().item_ix < NEAR_THE_START;
        v_flex()
            .relative()
            .size_full()
            .track_focus(&self.focus)
            .map(|view| takes_drops(view, &state, &self.viewer, &words, cx))
            .bg(cx.theme().background)
            .pt(habits(cx).title_bar_height)
            .child(
                div()
                    .flex_none()
                    .w_full()
                    .border_t_1()
                    .border_color(cx.theme().border),
            )
            .children(finding.and_then(|finding| self.find_bar(finding, &words, cx)))
            .children(banner)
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
            .when(is_page, |page| page.pb(layout::WIDE_GAP))
            .when_some(self.chat_parts.as_ref(), |page, parts| {
                page.child(parts.request.clone())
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
                                .child(parts.composer.clone()),
                        )
                    })
            })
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

fn banner(
    state: &State,
    conversation: &Conversation,
    source: &Source,
    words: &Words,
    cx: &App,
) -> Option<AnyElement> {
    let chat = state.chat_in(&source.viewer)?;
    let host = host_of(state, &source.viewer)?;
    let (status, about) = match chat.abilities.has_tab {
        true => (host.herdr_status(), about_herdr(host)),
        false => (host.status, told(host)),
    };
    let reload = || {
        let source = source.clone();
        Button::new("reload-conversation")
            .plain(cx)
            .small()
            .flex_none()
            .label(words.get(Text::TryAgain))
            .accessibility_label(words.get(Text::TryConversationAgain))
            .on_click(move |_, _, cx| source.act(PageAct::ReadAgain, cx))
    };
    let since = |at: Option<Timestamp>, text: Text| {
        let time = told_moment_in_a_sentence(at?, &ZonedDateTime::now(), words.0);
        Some(words.get(text).replace("{time}", &time))
    };
    let copy = |text| {
        since(
            conversation.read_at().filter(|_| conversation.is_offline()),
            text,
        )
    };
    let stopped = |title| Banner::new(title, Mark::stopped(conversation.is_offline()));
    let retry = || {
        about.can_retry.then(|| {
            tries_again(
                Button::new("retry-chat-host").plain(cx).small(),
                host,
                words,
            )
        })
    };
    let banner = match status {
        HostStatus::Removing => return None,
        HostStatus::Connected if let Some(trouble) = chat.source_trouble() => {
            stopped(source_is(trouble)).and(copy(Text::ShowingOfflineCopy))
        }
        HostStatus::Connected if conversation.not_reloaded.is_some() => {
            let read_at = conversation.not_reloaded.and_then(|kept| kept.read_at);
            stopped(Text::ConversationNotReloaded)
                .and(since(read_at, Text::ShowingWhatWasRead))
                .button(Some(reload()))
        }
        HostStatus::Connected if conversation.is_offline() && conversation.is_behind => {
            stopped(Text::ConversationNotReloaded)
                .and(copy(Text::ShowingOfflineCopy))
                .button(Some(reload()))
        }
        HostStatus::Connecting | HostStatus::Connected if conversation.is_offline() => {
            Banner::calm(Text::Connecting, Mark::Waiting).and(copy(Text::ShowingOfflineCopyFirst))
        }
        HostStatus::Connected if conversation.is_behind => Banner::waits(Text::ConversationBehind),
        HostStatus::Connected if conversation.has_caught_up() => {
            Banner::calm(Text::ConversationUpToDate, Mark::Done)
        }
        HostStatus::Connected => return None,
        HostStatus::Reconnecting => Banner::waits(Text::LostConnection),
        HostStatus::Connecting => Banner::waits(Text::Connecting),
        HostStatus::Troubled(HostTrouble::Offline) if conversation.is_offline() => {
            stopped(Text::OfflineCopy)
                .and(copy(Text::OfflineCopyReadAt))
                .button(retry())
        }
        HostStatus::Troubled(HostTrouble::Offline) if conversation.no_offline_copy.is_some() => {
            return None;
        }
        _ => {
            let banner = stopped(about.help).button(retry());
            banner.and(copy(Text::ShowingOfflineCopy))
        }
    };
    Some(banner.element(chat.source_name(), words, cx))
}

pub fn source_is(trouble: SourceTrouble) -> Text {
    match trouble {
        SourceTrouble::NotRunning => Text::SourceNotRunning,
        SourceTrouble::ReconnectRequired => Text::SourceNeedsPairing,
        SourceTrouble::UnsupportedVersion => Text::SourceTooOld,
        SourceTrouble::Unknown => Text::SourceUnclear,
    }
}

fn host_of<'a>(state: &'a State, viewer: &Viewer) -> Option<&'a Host> {
    let host = state.chat_in(viewer)?.key.host();
    state.hosts.iter().find(|known| known.id == *host)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Trouble,
    Offline,
    Waiting,
    Done,
}

impl Mark {
    fn stopped(shows_offline_copy: bool) -> Self {
        if shows_offline_copy {
            Self::Offline
        } else {
            Self::Trouble
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Trouble => IconName::TriangleAlert.into(),
            Self::Offline => MoreIcons::WifiOff.into(),
            Self::Waiting => IconName::LoaderCircle.into(),
            Self::Done => IconName::Check.into(),
        }
    }

    fn color(self) -> Token {
        match self {
            Self::Trouble | Self::Offline | Self::Waiting => Token::StatusNeedsYou,
            Self::Done => Token::AccentText,
        }
    }
}

struct Banner {
    title: Text,
    aside: Option<String>,
    mark: Mark,
    is_calm: bool,
    button: Option<Button>,
}

impl Banner {
    fn new(title: Text, mark: Mark) -> Self {
        Self {
            title,
            aside: None,
            mark,
            is_calm: false,
            button: None,
        }
    }

    fn waits(title: Text) -> Self {
        Self::new(title, Mark::Waiting)
    }

    fn calm(title: Text, mark: Mark) -> Self {
        Self {
            is_calm: true,
            ..Self::new(title, mark)
        }
    }

    fn and(self, aside: Option<String>) -> Self {
        Self { aside, ..self }
    }

    fn button(self, button: Option<Button>) -> Self {
        Self { button, ..self }
    }

    fn element(self, source_name: &str, words: &Words, cx: &App) -> AnyElement {
        let title = words.about(self.title, source_name);
        let told = match &self.aside {
            Some(aside) if title.ends_with(['.', '。', '…']) => format!("{title} {aside}"),
            Some(aside) => format!("{title}. {aside}"),
            None => title.clone(),
        };
        let (color, fill) = match (self.is_calm, self.mark) {
            (true, Mark::Waiting) => (Token::InkSecondary, cx.theme().secondary),
            (true, mark) => (mark.color(), cx.theme().secondary),
            (false, mark) => (mark.color(), theme::color(Token::NeedsYouWash, cx)),
        };
        let color = theme::color(color, cx);
        let is_heading = self.aside.is_some() || self.mark == Mark::Done;
        labelled("conversation-banner", Role::Status, told.into())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w_full()
            .gap(layout::GAP)
            .px(layout::PAGE_INSET)
            .py(layout::GAP)
            .bg(fill)
            .child(self.mark.icon().small().flex_none().text_color(color))
            .child(
                div()
                    .min_w_0()
                    .text_color(color)
                    .when(is_heading, |title| title.font_weight(FontWeight::SEMIBOLD))
                    .child(title),
            )
            .children(
                self.aside
                    .map(|aside| div().min_w_0().child(format!("· {aside}"))),
            )
            .children(self.button)
            .into_any_element()
    }
}

fn without_copy(why: NoOfflineCopy, host: &Host, words: &Words, cx: &App) -> AnyElement {
    let is_offline = host.status == HostStatus::Troubled(HostTrouble::Offline);
    let (title, help) = match why {
        NoOfflineCopy::NotRead if is_offline => {
            (Text::OfflineWithoutCopy, Text::OpenOnceToReadOffline)
        }
        NoOfflineCopy::NotRead => (Text::ChatWithoutCopy, Text::OpenOnceToReadOffline),
        NoOfflineCopy::TurnedOff if is_offline => (Text::HostNowOffline, Text::OfflineContentIsOff),
        NoOfflineCopy::TurnedOff => (Text::ChatWithoutCopy, Text::OfflineContentIsOff),
    };
    let settings = (why == NoOfflineCopy::TurnedOff).then(|| {
        Button::new("open-settings")
            .plain(cx)
            .label(words.get(Text::GoToSettings))
            .on_click(|_, _, cx| app::open_general_settings(cx))
    });
    let retry = is_offline.then(|| {
        let button = Button::new("retry-chat-host");
        let button = match why {
            NoOfflineCopy::NotRead => button.plain(cx),
            NoOfflineCopy::TurnedOff => button.main(cx),
        };
        tries_again(button, host, words)
    });
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .text_center()
        .gap(layout::GUIDE_GAP)
        .px(layout::PAGE_INSET)
        .child(
            div().id("without-copy-mark").test_support().child(
                Icon::new(MoreIcons::WifiOff)
                    .large()
                    .text_color(cx.theme().muted_foreground),
            ),
        )
        .child(heading(words.get(title), layout::TITLE_TEXT))
        .child(
            div()
                .max_w(layout::GUIDE_WIDTH)
                .child(note(words.get(help), cx)),
        )
        .child(h_flex().gap(layout::GAP).children(settings).children(retry))
        .into_any_element()
}

fn earlier_not_kept(words: &Words, cx: &App) -> Div {
    let line = || div().flex_1().h(px(1.)).bg(cx.theme().border);
    h_flex()
        .w_full()
        .justify_center()
        .px(layout::PAGE_INSET)
        .child(
            h_flex()
                .w_full()
                .max_w(layout::CONVERSATION_WIDTH)
                .pt(layout::MESSAGE_GAP)
                .gap(layout::WIDE_GAP)
                .child(line())
                .child(small_note(words.get(Text::EarlierNotKept), cx))
                .child(line()),
        )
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

pub fn mine(
    said: &UserSaid,
    id: &SharedString,
    words: &Words,
    size: TextSize,
    marks: &[HitMark],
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

fn sources_of(text: &RenderedText, range: Range<usize>) -> Vec<usize> {
    let source = text.source();
    let shown_by = |at: usize| {
        let shown = text.range_for_source(0..source.floor_char_boundary(at));
        shown.map_or(0, |shown| shown.end)
    };
    let source_of = |place: usize| {
        let (mut low, mut high) = (0, source.len());
        while low < high {
            let middle = (low + high).div_ceil(2);
            if shown_by(middle) <= place {
                low = middle;
            } else {
                high = middle - 1;
            }
        }
        source.floor_char_boundary(low)
    };
    let places = text.as_str()[range.clone()].char_indices();
    let places = places.map(|(at, _)| range.start + at).chain([range.end]);
    places.map(source_of).collect()
}

fn lines_of(state: &TextViewState, current: &[usize]) -> Vec<Bounds<Pixels>> {
    let mut lines: Vec<Bounds<Pixels>> = Vec::new();
    for sides in current.windows(2) {
        let from = state.bounds_for_source_offset(sides[0], CaretAffinity::Downstream);
        let to = state.bounds_for_source_offset(sides[1], CaretAffinity::Upstream);
        let Some(shown) = from.zip(to).map(|(from, to)| from.union(&to)) else {
            continue;
        };
        match lines.last_mut() {
            Some(line) if line.top() == shown.top() => *line = line.union(&shown),
            _ => lines.push(shown),
        }
    }
    lines
}

fn sized(text: Pixels, size: TextSize) -> Pixels {
    text * (f32::from(size.percent()) / 100.)
}

pub fn marked(
    text: SelectableText,
    colors: Vec<(Range<usize>, HighlightStyle)>,
    marks: &[HitMark],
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
    marks: &[HitMark],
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
    said_card(id, label, cx)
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
                    CopyLook::Beside(Text::Copy),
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
    let (row, toggles) = (row.clone(), look.source.clone());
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
            toggles.act(PageAct::ToggleSteps(row.clone()), cx);
        });
    let shown = steps.all.iter().filter(|_| steps.unfolded).enumerate();
    said_card(id, words.get(Text::StepResult).to_owned(), cx)
        .child(header)
        .children(shown.map(|(place, step)| {
            let id = SharedString::from(format!("{id}-{place}"));
            step_card(step, &id, look, cx)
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
    look: &StepsLook,
    cx: &App,
) -> AnyElement {
    let words = look.words;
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
    let mark = match letters.all.len() {
        1 => MoreIcons::CircleUser,
        _ => MoreIcons::UsersRound,
    };
    let about = about.map(|about| match &letters.all[..] {
        [only] if only.subject.is_some() => found_in(about, &only.id, look, cx),
        _ => StyledText::new(about),
    });
    let (row, toggles) = (row.clone(), look.source.clone());
    let header = Button::new(part(id, "toggle"))
        .ghost()
        .w_full()
        .h_auto()
        .min_h(layout::STEPS_HEIGHT)
        .py(layout::GAP)
        .accessibility_label(label)
        .aria_expanded(letters.unfolded)
        .child(
            h_flex()
                .w_full()
                .gap(layout::GAP)
                .when(look.size.percent() > 100, |header| header.items_start())
                .child(
                    h_flex()
                        .id(part(id, "fold"))
                        .test_support()
                        .flex_none()
                        .h(layout::LETTERS_MARK)
                        .child(Icon::new(icon).small().text_color(quiet)),
                )
                .child(
                    h_flex()
                        .id(part(id, "mark"))
                        .test_support()
                        .flex_none()
                        .justify_center()
                        .size(layout::LETTERS_MARK)
                        .rounded_full()
                        .bg(cx.theme().background)
                        .child(Icon::new(mark).small().text_color(quiet)),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .items_start()
                        .text_size(sized(layout::BODY_TEXT, look.size))
                        .whitespace_normal()
                        .child(
                            div()
                                .id(part(id, "who"))
                                .test_support()
                                .max_w_full()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .children(about.map(|about| {
                            div()
                                .id(part(id, "about"))
                                .test_support()
                                .max_w_full()
                                .text_size(sized(layout::LAST_MESSAGE_TEXT, look.size))
                                .text_color(quiet)
                                .child(about)
                        })),
                )
                .children(time.map(|time| letter_time(id, time, look, cx))),
        )
        .on_click(move |_, _, cx| {
            toggles.act(PageAct::ToggleSteps(row.clone()), cx);
        });
    let is_alone = letters.all.len() == 1;
    let header = match &letters.all[..] {
        [only] => can_be_copied(part(id, "head"), header, only, letters, words, cx),
        _ => can_all_be_copied(part(id, "head"), header, letters, words, cx),
    };
    let shown = letters.all.iter().filter(|_| letters.unfolded).enumerate();
    said_card(id, words.get(Text::AgentMessages).to_owned(), cx)
        .child(header)
        .children(shown.map(|(place, letter)| {
            let id = SharedString::from(format!("{id}-{place}"));
            let shown = letter_card(letter, is_alone, &id, &now, look, cx);
            can_be_copied(part(&id, "letter"), shown, letter, letters, words, cx)
        }))
        .into_any_element()
}

fn letter_card(
    letter: &AgentLetter,
    is_alone: bool,
    id: &SharedString,
    now: &ZonedDateTime,
    look: &StepsLook,
    cx: &App,
) -> Div {
    let words = look.words;
    let copied = letter.copied();
    let copy = CopyButton::new(
        part(id, "copy-letter"),
        Text::CopyMessage,
        CopyLook::Beside(Text::Copy),
        words,
        move |_| Some(copied.clone()),
    );
    let (heading, below) = match is_alone {
        true => (None, Some(h_flex().w_full().justify_end().child(copy))),
        false => {
            let time = letter.at.map(|at| told_shortly(at, now, words.0));
            let who = labelled(
                part(id, "heading"),
                Role::Label,
                letter.heading(words.0).into(),
            )
            .flex_1()
            .min_w(layout::LETTER_HEADING)
            .text_size(sized(layout::BODY_TEXT, look.size))
            .child(headed_by(letter, look, cx));
            let beside = h_flex()
                .flex_none()
                .ml_auto()
                .gap(layout::GAP)
                .children(time.map(|time| letter_time(id, time, look, cx)))
                .child(copy);
            let heading = h_flex()
                .w_full()
                .flex_wrap()
                .items_start()
                .gap_x(layout::GAP)
                .child(who)
                .child(beside);
            (Some(heading), None)
        }
    };
    let body = Some(&letter.body).filter(|body| !body.is_empty());
    v_flex()
        .w_full()
        .gap(layout::TIGHT_GAP)
        .pl(layout::LETTER_INSET)
        .pr(layout::WIDE_GAP)
        .py(layout::GAP)
        .border_t_1()
        .border_color(cx.theme().border)
        .children(heading)
        .children(body.map(|body| {
            let text = on_screen(body);
            let marks = marks(&text, look.finding, &letter.id, HitPlace::Text);
            let text = SelectableText::new(part(id, "text"), text).in_paint_order();
            labelled(part(id, "body"), Role::Label, body.clone().into())
                .text_size(sized(layout::BODY_TEXT, look.size))
                .child(marked(text, Vec::new(), &marks, false, cx))
        }))
        .children(below)
}

fn headed_by(letter: &AgentLetter, look: &StepsLook, cx: &App) -> StyledText {
    let heading = letter.heading(look.words.0);
    let who = letter.who(look.words.0).len();
    let looks = [
        (0..who, FontWeight::SEMIBOLD.into()),
        (who..heading.len(), cx.theme().muted_foreground.into()),
    ];
    let found = letter.subject.as_deref().map(|subject| {
        let start = heading.len() - subject.len();
        let marks = marks(subject, look.finding, &letter.id, HitPlace::Input);
        let marks = marks.iter().map(|mark| mark.style(false, cx));
        let marks = marks.map(|(at, look)| (start + at.start..start + at.end, look));
        marks.collect::<Vec<_>>()
    });
    let found = found.unwrap_or_default();
    StyledText::new(heading).with_highlights(combine_highlights(looks, found))
}

fn letter_time(
    id: &SharedString,
    time: String,
    look: &StepsLook,
    cx: &App,
) -> impl IntoElement + use<> {
    div()
        .id(part(id, "time"))
        .test_support()
        .flex_none()
        .text_size(sized(layout::SMALL_TEXT, look.size))
        .text_color(cx.theme().muted_foreground)
        .child(time)
}

fn found_in(subject: String, letter: &RowId, look: &StepsLook, cx: &App) -> StyledText {
    let marks = marks(&subject, look.finding, letter, HitPlace::Input);
    let marks = marks.iter().map(|mark| mark.style(false, cx));
    let marks = marks.collect::<Vec<_>>();
    StyledText::new(subject).with_highlights(marks)
}

fn can_be_copied(
    id: ElementId,
    shown: impl IntoElement,
    letter: &AgentLetter,
    letters: &AgentLetters,
    words: &Words,
    cx: &App,
) -> AnyElement {
    let one = words.copying(Text::CopyThisMessage, cx);
    let mut choices = vec![(one, letter.copied())];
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
    let name = words.copying(Text::CopyAllMessages, cx);
    let name = name.replace("{count}", &letters.all.len().to_string());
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

fn host_command(
    ran: &HostCommand,
    row: &RowId,
    (runs_for, stop): (Option<Duration>, Option<Button>),
    id: &SharedString,
    look: &StepsLook,
    cx: &App,
) -> AnyElement {
    let words = look.words;
    let quiet = cx.theme().muted_foreground;
    let time = runs_for.map(|time| {
        let time = told_duration(time, words);
        words.get(Text::RunningOnHost).replace("{time}", &time)
    });
    let ended = ran
        .output
        .as_ref()
        .map(|output| how_it_ended(output.exit_code, words, cx));
    let label = format!("{}: {}", words.get(Text::RanOnHost), ran.command);
    let is_running = time.is_some();
    let status = match time {
        Some(time) => Some((time, quiet, None)),
        None => ended,
    };
    let icon = match is_running {
        true => Spinner::new().small().into_any_element(),
        false => Icon::new(MoreIcons::SquareTerminal)
            .small()
            .flex_none()
            .text_color(quiet)
            .into_any_element(),
    };
    said_card(id, label, cx)
        .px(layout::WIDE_GAP)
        .py(layout::GAP)
        .gap(layout::TIGHT_GAP)
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .gap(layout::GAP)
                .child(icon)
                .when(!is_running, |line| {
                    line.child(
                        div()
                            .flex_none()
                            .text_size(layout::SMALL_TEXT)
                            .text_color(quiet)
                            .child(words.get(Text::RanOnHost)),
                    )
                })
                .child(div().flex_1().min_w_0().child(step_source(
                    part(id, "command"),
                    &ran.command,
                    (row, HitPlace::Input),
                    look,
                    cx,
                )))
                .children(status.map(|(told, color, mark)| {
                    labelled(part(id, "status"), Role::Status, told.clone().into())
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(layout::TIGHT_GAP)
                        .text_size(layout::SMALL_TEXT)
                        .text_color(color)
                        .children(mark)
                        .child(told)
                }))
                .children(stop),
        )
        .children(ran.output.as_ref().and_then(|output| {
            if output.is_left_out {
                return Some(details_left_out(words, cx).into_any_element());
            }
            let has_any = !output.text.is_empty() || output.truncated;
            has_any.then(|| result_card(output, row, id, look, cx))
        }))
        .into_any_element()
}

fn how_it_ended(code: Option<i64>, words: &Words, cx: &App) -> (String, Hsla, Option<Icon>) {
    match code {
        Some(0) => {
            let color = theme::color(Token::StatusWorking, cx);
            let mark = Icon::new(IconName::Check).xsmall().text_color(color);
            let told = words.get(Text::HostCommandDone).to_owned();
            (told, color, Some(mark))
        }
        Some(code) => {
            let told = words.get(Text::HostCommandDidNotSucceed);
            let told = told.replace("{code}", &code.to_string());
            (told, cx.theme().danger, Some(failure(cx).xsmall()))
        }
        None => {
            let told = words.get(Text::HostCommandEnded).to_owned();
            (told, cx.theme().muted_foreground, None)
        }
    }
}

fn told_duration(time: Duration, words: &Words) -> String {
    let seconds = time.as_secs();
    let text = match seconds {
        0..60 => Text::Seconds,
        _ => Text::MinutesAndSeconds,
    };
    let (minutes, seconds) = match text {
        Text::Seconds => (0, seconds),
        _ => (seconds / 60, seconds % 60),
    };
    words
        .get(text)
        .replace("{minutes}", &minutes.to_string())
        .replace("{seconds}", &seconds.to_string())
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
                })
                .children(open_work(step, id, look.source, words, cx)),
        )
        .when(!step.input().is_empty(), |card| {
            card.child({
                let place = HitPlace::Input;
                step_source(
                    part(id, "input"),
                    step.input(),
                    (step.id(), place),
                    look,
                    cx,
                )
            })
        })
        .when(step.is_left_out(), |card| {
            card.child(details_left_out(words, cx))
        })
        .children(
            step.result()
                .filter(|_| !step.is_left_out())
                .map(|result| result_card(result, step.id(), id, look, cx)),
        )
        .children(whole_output(step, id, look.source, words, cx))
        .into_any_element()
}

fn details_left_out(words: &Words, cx: &App) -> Div {
    div()
        .text_size(layout::SMALL_TEXT)
        .text_color(cx.theme().muted_foreground)
        .child(words.get(Text::DetailsLeftOut))
}

fn open_work(
    step: &ToolStep,
    id: &SharedString,
    source: &Source,
    words: &Words,
    cx: &App,
) -> Option<AnyElement> {
    let (call, source) = (step.work()?.to_owned(), source.clone());
    let open = Button::new(part(id, "open-work"))
        .plain(cx)
        .small()
        .label(words.get(Text::ViewStep))
        .accessibility_label(words.about(Text::OpenNamed, &step.title(words.0)))
        .on_click(move |_, _, cx| source.act(PageAct::OpenWork(call.clone()), cx));
    let open = div().flex_1().flex().justify_end().child(open);
    Some(open.into_any_element())
}

fn status_in(state: &State, viewer: &Viewer) -> ChatStatus {
    let chat = state.chat_in(viewer);
    chat.map_or(ChatStatus::Unknown, |chat| chat.status)
}

fn whole_output(
    step: &ToolStep,
    id: &SharedString,
    source: &Source,
    words: &Words,
    cx: &App,
) -> Option<AnyElement> {
    let read = |name: &'static str, label: Text| {
        let (row, source) = (step.id().clone(), source.clone());
        let read = Button::new(part(id, name))
            .plain(cx)
            .small()
            .label(words.get(label))
            .on_click(move |_, _, cx| source.act(PageAct::OpenOutput(row.clone()), cx));
        Some(h_flex().child(read).into_any_element())
    };
    if step.has_whole_output() {
        return read("read-output", Text::ReadWholeOutput);
    }
    let is_running = source
        .may_be_running
        .is_some_and(|is_running| is_running || step.runs_in_background());
    if is_running && step.may_print_more() {
        return read("read-output-so-far", Text::ReadOutputSoFar);
    }
    let is_cut = step.result().is_some_and(|result| result.truncated);
    if !is_cut || source.host_reads_outputs {
        return None;
    }
    let update = v_flex()
        .gap(layout::GAP)
        .child(small_note(words.get(Text::UpdateToReadOutput), cx))
        .child(Command::new(part(id, "update-for-output"), UPDATE, words));
    Some(update.into_any_element())
}

fn nothing_from_agent(view: &ChatView, viewer: &Viewer, words: &Words, cx: &App) -> AnyElement {
    let state = view.agent_page().map(|page| page.work.state);
    if state == Some(WorkState::Running) {
        let told = words.get(Text::NoAgentMessagesYetTold);
        return middle(
            MoreIcons::Clock,
            words.get(Text::NoAgentMessagesYet),
            Some(told),
            None,
            cx,
        );
    }
    middle(
        MoreIcons::File,
        words.get(Text::AgentMessagesNotHere),
        None,
        Some(back_to_chat(viewer, words, cx)),
        cx,
    )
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
                step_source(part(id, "result-text"), &text, place, look, cx)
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

pub fn wrapped_source(id: ElementId, text: &str, cx: &App) -> Div {
    div()
        .w_full()
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(layout::LAST_MESSAGE_TEXT)
        .child(SelectableText::new(id, on_screen(text)).in_paint_order())
}

fn step_source(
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_offline_copy_is_marked_as_offline() {
        assert_eq!(Mark::stopped(true), Mark::Offline);
        assert_eq!(Mark::stopped(false), Mark::Trouble);
    }

    #[test]
    fn a_conversation_brought_up_to_date_is_told_in_green() {
        assert_eq!(Mark::Done.color(), Token::AccentText);
    }
}
