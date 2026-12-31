use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Div, ElementId, Entity, FocusHandle, Focusable as _, FontWeight,
    HighlightStyle, Hsla, Role, ScrollHandle, SharedString, StyledText, Subscription, Window, div,
};
use jiff::ZonedDateTime;
use purrdr_desktop_core::{
    Action, AddingHost, Chat, ChatKey, ChatStatus, Columns, Desktop, FirstStep, Host, HostIcon,
    HostStatus, State, Step, Text, Token, Typed, one_line, told_time,
};

use crate::add_host::tells_next_step_of;
use crate::arrangement::{only_one_host, sort_and_filter};
use crate::commands::{open_in_new_window, why_tabs_stay, why_workspaces_stay};
use crate::controls::capsule;
use crate::diagnostic_view::offer;
use crate::host_status::told;
use crate::keys::{ChatDown, ChatUp, OpenChat};
use crate::menu::{Choice, Menu, has_context_menu};
use crate::parts::{Words, labelled, note, sidebar, text_button, try_again};
use crate::system::{habits, running};
use crate::{app, first_steps, host_icon, layout, platform_ime, theme};

pub struct ChatList {
    desktop: Entity<Desktop>,
    search: Entity<InputState>,
    list: FocusHandle,
    scroll: ScrollHandle,
    selected: Option<ChatKey>,
    has_typed: bool,
    _typed: Subscription,
}

#[derive(Clone, Copy)]
struct Colors {
    fill: Option<Hsla>,
    text: Hsla,
    quiet: Hsla,
    on_fill: bool,
}

fn has_text(field: &Entity<InputState>, cx: &App) -> bool {
    let field = field.read(cx);
    field.is_composing() || !field.value().is_empty()
}

fn search_hint(state: &State, cx: &App) -> &'static str {
    if habits(cx).mac_look {
        ""
    } else {
        Words(state.language).get(Text::SearchChats)
    }
}

impl ChatList {
    pub fn new(desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = desktop.read(cx).state();
        let placeholder = search_hint(state, cx);
        let typed = state.search().to_owned();
        let search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(placeholder)
                .default_value(typed)
                .clean_on_escape()
        });
        let typed = cx.subscribe_in(
            &search,
            window,
            |this, search, event, window, cx| match event {
                InputEvent::Change => {
                    let typed = Typed::new(search.read(cx).value().to_string());
                    app::apply_later(Action::SearchChats(typed), cx);
                }
                InputEvent::PressEnter { .. } => {
                    this.focus(window, cx);
                    app::open_to_write(Action::OpenSelectedChat, cx);
                }
                _ => {}
            },
        );
        cx.on_blur(&search.focus_handle(cx), window, |_, window, cx| {
            if window.is_window_active() {
                platform_ime::cancel_composition(window, cx);
            }
        })
        .detach();
        let has_typed = has_text(&search, cx);
        cx.observe(&search, |this, search, cx| {
            let has_typed = has_text(&search, cx);
            if has_typed != this.has_typed {
                this.has_typed = has_typed;
                cx.notify();
            }
        })
        .detach();
        cx.observe_in(&desktop, window, Self::changed).detach();
        let list = cx.focus_handle().tab_stop(true);
        cx.on_focus(&list, window, |_, _, cx| cx.notify()).detach();
        cx.on_blur(&list, window, |_, _, cx| cx.notify()).detach();
        cx.observe_window_activation(window, |_, _, cx| cx.notify())
            .detach();
        Self {
            desktop,
            search,
            list,
            scroll: ScrollHandle::new(),
            selected: None,
            has_typed,
            _typed: typed,
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.list, cx);
    }

    pub fn focus_search(&self, window: &mut Window, cx: &mut App) {
        self.search
            .update(cx, |search, cx| search.focus(window, cx));
    }

    fn changed(&mut self, desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) {
        let state = desktop.read(cx).state().clone();
        let placeholder = search_hint(&state, cx);
        self.search.update(cx, |search, cx| {
            search.set_placeholder(placeholder, window, cx);
        });
        let selected = state.selected_chat().map(|chat| chat.key.clone());
        if selected != self.selected {
            self.selected = selected;
            self.scroll_to_selected(&state);
        }
        cx.notify();
    }

    fn scroll_to_selected(&self, state: &State) {
        let pinned = state.pinned_chats();
        if pinned.iter().any(|chat| state.is_selected(&chat.key)) {
            return self.scroll.scroll_to_item(0);
        }
        let mut listed = state.listed_chats().into_iter();
        if let Some(index) = listed.position(|chat| state.is_selected(&chat.key)) {
            let above = usize::from(!pinned.is_empty());
            self.scroll.scroll_to_item(above + index);
        }
    }

    fn colors(&self, selected: bool, window: &Window, cx: &App) -> Colors {
        let in_front = window.is_window_active() && self.list.is_focused(window);
        let on_fill = theme::color(Token::OnFill, cx);
        match (selected, in_front) {
            (true, true) => Colors {
                fill: Some(theme::color(Token::SelectedFill, cx)),
                text: on_fill,
                quiet: on_fill,
                on_fill: true,
            },
            (true, false) => Colors {
                fill: Some(theme::color(Token::SurfaceSelected, cx)),
                text: cx.theme().foreground,
                quiet: cx.theme().muted_foreground,
                on_fill: false,
            },
            (false, _) => Colors {
                fill: None,
                text: cx.theme().foreground,
                quiet: cx.theme().muted_foreground,
                on_fill: false,
            },
        }
    }

    fn chat(&self, chat: &Chat, state: &State, shown: Div, colors: Colors, cx: &App) -> AnyElement {
        let words = Words(state.language);
        let (opened, turned) = (chat.key.clone(), chat.key.clone());
        let (is_muted, is_unread) = (state.is_muted(&chat.key), state.is_unread(&chat.key));
        let pin = words.get(if state.is_pinned(&chat.key) {
            Text::Unpin
        } else {
            Text::Pin
        });
        let beside = words.get(open_in_new_window(running(cx)));
        let mute = words.get(if is_muted { Text::Unmute } else { Text::Mute });
        let mark = words.get(Text::MarkUnread);
        let blocked = state.tabs_blocked(&chat.key);
        let why = blocked.map(|blocked| words.get(why_tabs_stay(blocked)));
        let rename = words.asking(Text::RenameTabEllipsis, cx);
        let show_layout = words.get(Text::ShowLayout);
        let worktree = words.asking(Text::NewWorktreeEllipsis, cx);
        let not_in_git = state.workspace_not_in_git(&chat.key);
        let not_in_git = not_in_git.filter(|_| blocked.is_none());
        let not_in_git = not_in_git.map(|name| words.about(Text::NotInGit, name));
        let close = words.asking(Text::CloseTabEllipsis, cx);
        let workspace = words
            .get(Text::WorkspaceNamed)
            .replace("{workspace}", &chat.workspace);
        let workspace_blocked = state.workspace_blocked(&chat.key);
        let why_workspace =
            workspace_blocked.map(|blocked| words.get(why_workspaces_stay(blocked)));
        let rename_workspace = words.asking(Text::RenameWorkspaceEllipsis, cx);
        let close_workspace = words.asking(Text::CloseWorkspaceEllipsis, cx);
        let has_tab = chat.abilities.has_tab;
        let hover = theme::color(Token::PressedWash, cx);
        let shown = shown
            .id(ElementId::Name(chat.key.to_string().into()))
            .role(Role::ListBoxOption)
            .aria_label(described(chat, state, &words))
            .aria_selected(state.is_selected(&chat.key))
            .test_support()
            .rounded(layout::ROW_RADIUS)
            .text_color(colors.text)
            .map(|row| match colors.fill {
                Some(fill) => row.bg(fill),
                None => row.hover(|row| row.bg(hover)),
            })
            .on_click(move |event, _, cx| {
                if event.click_count() == 2 {
                    app::open_chat_window(opened.clone(), cx);
                } else {
                    app::open_from_list(opened.clone(), cx);
                }
            });
        let menu = move |_: &mut Window, _: &mut App| {
            let (pinned, muted, unread) = (turned.clone(), turned.clone(), turned.clone());
            let (renamed, closed, laid_out) = (turned.clone(), turned.clone(), turned.clone());
            let (branched, opened) = (turned.clone(), turned.clone());
            let (named, shut) = (turned.clone(), turned.clone());
            let menu = Menu::new()
                .choice(Choice::new(beside).on_choose(move |_, cx| {
                    app::open_chat_window(opened.clone(), cx);
                }))
                .separator()
                .choice(Choice::new(pin).on_choose(move |_, cx| {
                    app::apply_later(Action::TogglePin(pinned.clone()), cx);
                }))
                .choice(Choice::new(mute).on_choose(move |_, cx| {
                    app::apply_later(Action::ToggleMute(muted.clone()), cx);
                }))
                .choice(
                    Choice::new(mark)
                        .disabled(is_unread)
                        .on_choose(move |_, cx| {
                            app::apply_later(Action::MarkUnread(unread.clone()), cx);
                        }),
                );
            if !has_tab {
                return menu;
            }
            let menu = menu.separator();
            let menu = match why {
                Some(why) => menu.choice(Choice::new(why).disabled(true)),
                None => menu,
            };
            let menu = menu
                .choice(
                    Choice::new(rename.clone())
                        .disabled(blocked.is_some())
                        .on_choose(move |_, cx| {
                            app::change_from_list(Action::RenameTab(renamed.clone()), cx);
                        }),
                )
                .choice(Choice::new(show_layout).on_choose(move |_, cx| {
                    app::apply_later(Action::ShowLayout(laid_out.clone()), cx);
                }));
            let menu = match &not_in_git {
                Some(why) => menu.choice(Choice::new(why.clone()).disabled(true)),
                None => menu,
            };
            let menu = menu
                .choice(
                    Choice::new(worktree.clone())
                        .disabled(blocked.is_some() || not_in_git.is_some())
                        .on_choose(move |_, cx| {
                            app::apply_later(Action::NewWorktree(branched.clone()), cx);
                        }),
                )
                .choice(
                    Choice::new(close.clone())
                        .disabled(blocked.is_some())
                        .on_choose(move |_, cx| {
                            app::change_from_list(Action::CloseTab(closed.clone()), cx);
                        }),
                )
                .separator()
                .heading(workspace.clone());
            let menu = match why_workspace {
                Some(why) => menu.choice(Choice::new(why).disabled(true)),
                None => menu,
            };
            menu.choice(
                Choice::new(rename_workspace.clone())
                    .disabled(workspace_blocked.is_some())
                    .on_choose(move |_, cx| {
                        app::change_from_list(Action::RenameWorkspace(named.clone()), cx);
                    }),
            )
            .choice(
                Choice::new(close_workspace.clone())
                    .disabled(workspace_blocked.is_some())
                    .on_choose(move |_, cx| {
                        app::change_from_list(Action::CloseWorkspace(shut.clone()), cx);
                    }),
            )
        };
        has_context_menu(shown, menu, cx)
    }

    fn pinned(&self, state: &State, window: &Window, cx: &App) -> Option<Div> {
        let chats = state.pinned_chats();
        let grid = h_flex().w_full().flex_none().flex_wrap().items_start();
        (!chats.is_empty()).then(|| {
            grid.pb(layout::GAP).children(chats.into_iter().map(|chat| {
                let colors = self.colors(state.is_selected(&chat.key), window, cx);
                let shown = v_flex()
                    .w(layout::PINNED_WIDTH)
                    .flex_none()
                    .items_center()
                    .gap(layout::TIGHT_GAP)
                    .p(layout::PINNED_INSET)
                    .child(avatar(chat, true, unread_dot(chat, state, colors, cx), cx))
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .text_center()
                            .text_size(layout::SMALL_TEXT)
                            .font_weight(name_weight(chat, state))
                            .child(SharedString::from(chat.name.clone())),
                    )
                    .when(state.is_muted(&chat.key), |shown| {
                        let muted = Words(state.language).get(Text::Muted);
                        shown.child(small_line(true, colors).child(muted))
                    });
                self.chat(chat, state, shown, colors, cx)
            }))
        })
    }

    fn row(
        &self,
        chat: &Chat,
        state: &State,
        now: &ZonedDateTime,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let words = Words(state.language);
        let colors = self.colors(state.is_selected(&chat.key), window, cx);
        let (aside, aside_color) = match chat.status {
            ChatStatus::NeedsYou => (
                words.get(Text::NeedsYou).to_owned(),
                theme::color(Token::StatusNeedsYou, cx),
            ),
            ChatStatus::Working => (
                words.get(Text::Working).to_owned(),
                theme::color(Token::StatusWorking, cx),
            ),
            _ => (
                chat.last_active
                    .map(|at| told_time(at, now, state.language))
                    .unwrap_or_default(),
                colors.quiet,
            ),
        };
        let found = state.found_in(&chat.name).into_iter();
        let name = StyledText::new(chat.name.clone()).with_highlights(
            found
                .map(|place| (place, found_style(cx)))
                .collect::<Vec<_>>(),
        );
        let is_muted = state.is_muted(&chat.key);
        let names_sources = state.names_sources();
        let mut hosts = state.hosts.iter();
        let host = hosts.find(|host| host.id == *chat.key.host());
        let host_icon = host.map(|host| host.icon);
        let host_icon = host_icon.filter(|icon| *icon != HostIcon::None);
        let shown = h_flex()
            .w_full()
            .flex_none()
            .h(layout::CHAT_ROW_HEIGHT)
            .gap(layout::CHAT_ROW_GAP)
            .px(layout::CHAT_ROW_INSET)
            .child(avatar(chat, false, unread_dot(chat, state, colors, cx), cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        h_flex()
                            .w_full()
                            .gap(layout::GAP)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(name_weight(chat, state))
                                    .child(name),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(layout::SMALL_TEXT)
                                    .when(chat.status == ChatStatus::NeedsYou, |aside| {
                                        aside.font_weight(FontWeight::SEMIBOLD)
                                    })
                                    .text_color(if colors.on_fill {
                                        colors.text
                                    } else {
                                        aside_color
                                    })
                                    .child(aside),
                            ),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .gap(layout::TAG_GAP)
                            .when(state.replied_while_away(&chat.key), |line| {
                                line.child(away_tag(words.get(Text::WhileAway), colors, cx))
                            })
                            .child(
                                quiet_line(
                                    one_line(chat.last_message().unwrap_or_default()),
                                    colors,
                                )
                                .flex_1()
                                .min_w_0()
                                .text_size(layout::LAST_MESSAGE_TEXT),
                            ),
                    )
                    .child(
                        small_line(is_muted, colors)
                            .w_full()
                            .children(is_muted.then(|| format!("{} ·", words.get(Text::Muted))))
                            .children(host_icon.map(host_mark))
                            .child(quiet_line(chat.host.clone(), colors).w_auto().min_w_0())
                            .children(names_sources.then(|| source_tag(chat, colors, cx))),
                    ),
            );
        self.chat(chat, state, shown, colors, cx)
    }

    fn list(&self, state: &State, window: &Window, cx: &App) -> impl IntoElement + use<> {
        let now = ZonedDateTime::now();
        let listed = state.listed_chats();
        div()
            .id("chats")
            .role(Role::ListBox)
            .aria_label(Words(state.language).get(Text::ChatMenu))
            .test_support()
            .track_focus(&self.list)
            .key_context("ChatList")
            .on_action(|_: &OpenChat, _, cx| app::open_to_write(Action::OpenSelectedChat, cx))
            .track_scroll(&self.scroll)
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(layout::SIDEBAR_INSET)
            .pb(layout::SIDEBAR_INSET)
            .children(self.pinned(state, window, cx))
            .children(
                listed
                    .into_iter()
                    .map(|chat| self.row(chat, state, &now, window, cx)),
            )
            .children(empty_note(state).map(|text| {
                div()
                    .py(layout::PAGE_INSET)
                    .px(layout::GAP)
                    .text_center()
                    .child(note(&text, cx))
            }))
    }
}

impl Render for ChatList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state().clone();
        let words = Words(state.language);
        let hints = state.hosts.iter().enumerate();
        let columns = Columns::for_width(window.viewport_size().width.as_f32());
        let is_beside = state.panes(columns).content;
        let hints = hints.filter(|(_, host)| {
            state.shows_host(&host.id) && !(is_beside && tells_next_step_of(host, &state))
        });
        let label = words.get(Text::SearchChats);
        let search = Input::new(&self.search)
            .id("search-chats")
            .aria_label(label)
            .cleanable(true);
        let icon = Icon::new(IconName::Search);
        let search = if habits(cx).mac_look {
            let quiet = theme::color(Token::InkPlaceholder, cx);
            let prefix =
                div()
                    .relative()
                    .child(icon.text_color(quiet))
                    .when(!self.has_typed, |prefix| {
                        prefix.child(
                            h_flex()
                                .absolute()
                                .left(layout::SEARCH_HINT_START)
                                .top_0()
                                .bottom_0()
                                .whitespace_nowrap()
                                .text_color(quiet)
                                .child(label),
                        )
                    });
            capsule(search.prefix(prefix), cx).h(layout::SEARCH_HEIGHT)
        } else {
            search.prefix(icon.text_color(cx.theme().muted_foreground))
        };
        sidebar(window, cx)
            .w_full()
            .key_context("Chats")
            .on_action(|_: &ChatUp, _, cx| {
                app::apply_later(Action::MoveSelection(Step::Previous), cx);
            })
            .on_action(|_: &ChatDown, _, cx| {
                app::apply_later(Action::MoveSelection(Step::Next), cx);
            })
            .child(
                v_flex()
                    .flex_none()
                    .px(layout::SIDEBAR_INSET)
                    .pb(layout::GAP)
                    .gap(layout::TIGHT_GAP)
                    .when(!state.hosts.is_empty(), |top| {
                        top.child(
                            h_flex()
                                .gap(layout::SEARCH_GAP)
                                .child(div().flex_1().min_w_0().child(search))
                                .child(sort_and_filter(&state, words, cx)),
                        )
                    })
                    .children(only_one_host(&state, &words, cx))
                    .children(state.is_searching().then(|| {
                        let count = state.listed_chats().len();
                        h_flex()
                            .px(layout::GAP)
                            .pt(layout::TIGHT_GAP)
                            .child(note(&results(count, &words), cx))
                    }))
                    .children(offer(&state, &words, cx).map(|offer| offer.mt(layout::TIGHT_GAP)))
                    .children(hints.filter_map(|(index, host)| hint(index, host, &words, cx)))
                    .children(not_reloaded(&state, &words, cx)),
            )
            .child(self.list(&state, window, cx))
    }
}

fn not_reloaded(state: &State, words: &Words, cx: &App) -> Option<AnyElement> {
    let line = match &state.chats_not_reloaded()[..] {
        [] => return None,
        [host] => words.about(Text::ChatsNotReloaded, &host.name),
        hosts => words
            .get(Text::ChatsOfHostsNotReloaded)
            .replace("{count}", &hosts.len().to_string()),
    };
    let color = cx.theme().danger;
    let again = text_button("reload-chats", theme::color(Token::AccentText, cx), cx)
        .flex_none()
        .label(words.get(Text::TryAgain))
        .accessibility_label(words.get(Text::TryChatsAgain))
        .on_click(|_, _, cx| app::apply_later(Action::ReloadHosts, cx));
    let shown = labelled("chats-not-reloaded", Role::Status, line.clone().into())
        .flex()
        .items_center()
        .w_full()
        .gap(layout::GAP)
        .min_h(layout::CONTROL_SIZE)
        .pl(layout::GAP)
        .text_color(color)
        .child(Icon::new(IconName::TriangleAlert).flex_none())
        .child(div().flex_1().min_w_0().child(line))
        .child(again);
    Some(shown.into_any_element())
}

fn hint(index: usize, host: &Host, words: &Words, cx: &App) -> Option<AnyElement> {
    let told = told(host);
    let (line, help) = match host.no_tool_works() {
        true => (Text::NameHasNoWorkingTool, Text::NoWorkingToolHelp),
        false => (told.hint?, told.help),
    };
    let line = words.about(line, &host.name);
    let help = words.get(help);
    let label = if told.troubled {
        format!("{line}. {help}")
    } else {
        line.clone()
    };
    let shown = h_flex()
        .id(("host-hint", index))
        .role(Role::Status)
        .aria_label(label)
        .test_support()
        .w_full()
        .gap(layout::GAP)
        .min_h(layout::CONTROL_SIZE)
        .pl(layout::GAP)
        .text_color(if told.troubled {
            cx.theme().danger
        } else {
            cx.theme().muted_foreground
        })
        .when(!told.troubled, |row| {
            let color = cx.theme().muted_foreground;
            row.child(Spinner::new().small().color(color))
        })
        .when(told.troubled, |row| {
            row.child(Icon::new(IconName::TriangleAlert).flex_none())
                .tooltip(move |window, cx| Tooltip::new(help).build(window, cx))
        })
        .child(div().flex_1().min_w_0().child(line))
        .when(told.can_retry, |row| {
            row.child(try_again(("try-host", index), host, words, cx))
        });
    Some(shown.into_any_element())
}

fn empty_note(state: &State) -> Option<String> {
    let words = Words(state.language);
    let adding = match &state.adding_host {
        Some(AddingHost::Added(host)) => state.first_step(host),
        _ => None,
    };
    let here = adding.filter(|_| !state.has_chats_shown());
    if let Some(here) = here {
        return first_steps::sidebar_note(&here, &words)
            .or_else(|| Some(words.get(empty(state)?).to_owned()));
    }
    let text = match state.start_here() {
        Some(here) if here.step != FirstStep::Start => Some(Text::NoChatsYet),
        _ => empty(state),
    };
    text.map(|text| words.get(text).to_owned())
}

fn empty(state: &State) -> Option<Text> {
    if state.has_chats_shown() {
        return None;
    }
    let hosts = state.hosts.iter();
    let hosts: Vec<_> = hosts.filter(|host| state.shows_host(&host.id)).collect();
    let waiting = |host: &&Host| {
        matches!(
            host.status,
            HostStatus::Connecting | HostStatus::Reconnecting
        )
    };
    Some(if hosts.is_empty() {
        Text::NoChats
    } else if hosts.iter().any(waiting) {
        Text::LoadingChats
    } else if hosts
        .iter()
        .any(|host| host.status == HostStatus::Connected)
    {
        Text::NoChatsYet
    } else if hosts[0].no_tool_works() {
        Text::NoWorkingToolHelp
    } else {
        told(hosts[0]).help
    })
}

fn results(count: usize, words: &Words) -> String {
    match count {
        0 => words.get(Text::NoResults).to_owned(),
        1 => words.get(Text::OneResult).to_owned(),
        _ => words
            .get(Text::Results)
            .replace("{count}", &count.to_string()),
    }
}

pub(crate) fn status_name(status: ChatStatus) -> Option<Text> {
    match status {
        ChatStatus::NeedsYou => Some(Text::NeedsYou),
        ChatStatus::Working => Some(Text::Working),
        ChatStatus::Done => Some(Text::Done),
        ChatStatus::Idle => Some(Text::Idle),
        ChatStatus::Unknown => None,
    }
}

fn described(chat: &Chat, state: &State, words: &Words) -> SharedString {
    let parts = [
        Some(chat.name.as_str()),
        state.is_unread(&chat.key).then(|| words.get(Text::Unread)),
        state
            .replied_while_away(&chat.key)
            .then(|| words.get(Text::RepliedWhileAway)),
        status_name(chat.status).map(|status| words.get(status)),
        state.is_muted(&chat.key).then(|| words.get(Text::Muted)),
        chat.last_message(),
        Some(&chat.host),
        state.names_sources().then(|| chat.source_name()),
    ];
    let parts: Vec<_> = parts.into_iter().flatten().collect();
    parts.join(", ").into()
}

fn small_line(is_muted: bool, colors: Colors) -> Div {
    let icon = Icon::new(MoreIcons::BellOff).size(layout::MUTED_ICON);
    h_flex()
        .gap(layout::TIGHT_GAP)
        .text_size(layout::SMALL_TEXT)
        .text_color(colors.quiet)
        .children(is_muted.then(|| icon.flex_none()))
}

fn host_mark(icon: HostIcon) -> impl IntoElement {
    let picture = host_icon::picture(icon).size(layout::MUTED_ICON);
    div()
        .id("chat-host-icon")
        .test_support()
        .flex_none()
        .child(picture)
}

fn away_tag(text: &'static str, colors: Colors, cx: &App) -> Div {
    let fill = if colors.on_fill {
        theme::color(Token::PressedWash, cx)
    } else {
        cx.theme().border
    };
    div()
        .flex_none()
        .px(layout::TAG_INSET)
        .rounded(layout::TAG_RADIUS)
        .bg(fill)
        .text_size(layout::BADGE_TEXT)
        .text_color(colors.text)
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

fn source_tag(chat: &Chat, colors: Colors, cx: &App) -> impl IntoElement + use<> {
    let name = SharedString::from(chat.source_name().to_owned());
    let border = if colors.on_fill {
        colors.text
    } else {
        cx.theme().border
    };
    div()
        .id("chat-source")
        .test_support()
        .flex_none()
        .ml(layout::TAG_GAP - layout::TIGHT_GAP)
        .px(layout::TAG_INSET)
        .rounded(layout::TAG_RADIUS)
        .border_1()
        .border_color(border)
        .text_size(layout::BADGE_TEXT)
        .child(name)
}

fn quiet_line(text: String, colors: Colors) -> Div {
    div()
        .w_full()
        .truncate()
        .text_color(colors.quiet)
        .child(SharedString::from(text))
}

fn found_style(cx: &App) -> HighlightStyle {
    HighlightStyle {
        background_color: Some(theme::color(Token::SearchHighlight, cx)),
        ..HighlightStyle::default()
    }
}

fn name_weight(chat: &Chat, state: &State) -> FontWeight {
    if state.is_unread(&chat.key) || state.is_selected(&chat.key) {
        FontWeight::SEMIBOLD
    } else {
        FontWeight::NORMAL
    }
}

fn unread_dot(
    chat: &Chat,
    state: &State,
    colors: Colors,
    cx: &App,
) -> Option<impl IntoElement + use<>> {
    let color = if colors.on_fill {
        colors.text
    } else {
        theme::color(Token::AccentText, cx)
    };
    let dot = div().id("unread").test_support();
    let dot = dot.size(layout::UNREAD_DOT).rounded_full().bg(color);
    state.is_unread(&chat.key).then_some(dot)
}

fn avatar(chat: &Chat, large: bool, dot: Option<impl IntoElement>, cx: &App) -> Div {
    let (size, text) = if large {
        (layout::PINNED_AVATAR, layout::WELCOME_TEXT)
    } else {
        (layout::AVATAR, layout::BASE_TEXT)
    };
    h_flex()
        .relative()
        .flex_none()
        .justify_center()
        .size(size)
        .rounded_full()
        .bg(theme::color(chat.avatar(), cx))
        .text_color(theme::color(Token::OnFill, cx))
        .text_size(text)
        .font_weight(FontWeight::SEMIBOLD)
        .child(chat.initial())
        .children(dot.map(|dot| {
            h_flex()
                .absolute()
                .h_full()
                .left(-layout::UNREAD_DOT_INSET)
                .child(dot)
        }))
        .children(badge(chat.status, cx).map(|badge| {
            h_flex()
                .absolute()
                .right(-layout::TIGHT_GAP)
                .bottom(-layout::TIGHT_GAP)
                .justify_center()
                .size(layout::BADGE)
                .rounded_full()
                .bg(cx.theme().sidebar)
                .child(badge)
        }))
}

pub(crate) fn badge(status: ChatStatus, cx: &App) -> Option<AnyElement> {
    let idle = theme::color(Token::StatusIdle, cx);
    let icon = |icon: IconName, color| {
        Icon::new(icon)
            .size(layout::BADGE_ICON)
            .text_color(color)
            .into_any_element()
    };
    Some(match status {
        ChatStatus::NeedsYou => h_flex()
            .justify_center()
            .size(layout::BADGE_ICON)
            .rounded_full()
            .bg(theme::color(Token::StatusNeedsYou, cx))
            .text_color(theme::color(Token::Page, cx))
            .text_size(layout::BADGE_TEXT)
            .font_weight(FontWeight::BOLD)
            .child("!")
            .into_any_element(),
        ChatStatus::Working => icon(
            IconName::LoaderCircle,
            theme::color(Token::StatusWorking, cx),
        ),
        ChatStatus::Done => icon(IconName::Check, idle),
        ChatStatus::Idle => div()
            .size(layout::BADGE_RING)
            .rounded_full()
            .border_2()
            .border_color(idle)
            .into_any_element(),
        ChatStatus::Unknown => return None,
    })
}
