use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    Anchor, AnyElement, App, Context, Div, ElementId, Render, Role, SharedString, Window, div,
    transparent_black,
};
use purrdr_desktop_core::{
    Action, ConnectionId, ConnectionMethod, Connections, Host, HostId, HostStatus, Removal, State,
    Text, Token,
};

use crate::host_status::{help, method, told};
use crate::keys::{MoveDown, MoveUp};
use crate::parts::{
    Words, ask_to_remove, bordered_card, card, heading, left_on_host, note, paragraph, set_apart,
    text_button, try_again, warning,
};
use crate::system::habits;
use crate::{app, backup, layout, theme};

pub const ROW: &str = "ConnectionMethod";

struct Dragged {
    host: HostId,
    method: ConnectionId,
    from: usize,
    name: SharedString,
}

struct DraggedName(SharedString);

impl Render for DraggedName {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        bordered_card(cx)
            .w_auto()
            .max_w(layout::DIALOG_WIDTH)
            .py(layout::GAP)
            .text_size(layout::BODY_TEXT)
            .text_color(cx.theme().foreground)
            .child(self.0.clone())
    }
}

pub fn summary(index: usize, host: &Host, words: &Words, cx: &App) -> Button {
    let count = host.connections.all().len();
    let kind = method(host.connections.current().kind, words);
    let shown = match count {
        1 => kind.to_owned(),
        _ => words
            .about(Text::OneOfConnections, kind)
            .replace("{count}", &count.to_string()),
    };
    let label = words.about(Text::ConnectionsForHost, &host.name);
    let id = host.id.clone();
    Button::new(("show-connections", index))
        .ghost()
        .w_full()
        .h_auto()
        .px(layout::CARD_INSET)
        .py(layout::GAP)
        .accessibility_label(format!("{label}: {shown}"))
        .child(
            h_flex()
                .w_full()
                .justify_between()
                .gap(layout::WIDE_GAP)
                .child(words.get(Text::Connections))
                .child(
                    h_flex()
                        .gap(layout::GAP)
                        .text_color(cx.theme().muted_foreground)
                        .child(shown)
                        .child(Icon::new(IconName::ChevronRight).small()),
                ),
        )
        .on_click(move |_, _, cx| app::apply_later(Action::ShowConnections(id.clone()), cx))
}

pub fn page(state: &State, host: &Host, words: &Words, cx: &App) -> Div {
    let told = told(host);
    let methods = host.connections.all();
    let is_settled = !matches!(host.status, HostStatus::Removing | HostStatus::NotRemoved);
    let not_saved = state.connections_not_saved.as_ref() == Some(&host.id);
    let id = host.id.clone();
    let left = state.left_on_host.as_ref();
    let status = match host.using_instead() {
        Some(_) if !told.troubled => words.get(help(host)).to_owned(),
        _ => backup::status(host, words),
    };
    let status = if told.troubled {
        warning(&status, cx).into_any_element()
    } else {
        note(&status, cx).into_any_element()
    };
    v_flex()
        .w_full()
        .items_start()
        .gap(layout::GUIDE_GAP)
        .child(
            text_button("leave-connections", theme::color(Token::AccentText, cx), cx)
                .icon(IconName::ChevronLeft)
                .label(words.get(Text::Back))
                .accessibility_label(words.get(Text::BackToHosts))
                .on_click(|_, _, cx| app::apply_later(Action::LeaveConnections, cx)),
        )
        .child(
            v_flex()
                .w_full()
                .gap(layout::TIGHT_GAP)
                .child(set_apart(
                    "host-name",
                    heading(&host.name, layout::TITLE_TEXT),
                ))
                .child(
                    h_flex()
                        .w_full()
                        .gap(layout::GAP)
                        .child(div().flex_1().min_w_0().child(status))
                        .when(backup::can_retry(host), |line| {
                            line.child(try_again("try-shown-host", host, words, cx))
                        }),
                ),
        )
        .children(backup::notice(host, words, cx))
        .child(
            v_flex()
                .w_full()
                .gap(layout::GAP)
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .gap(layout::GAP)
                        .child(heading(words.get(Text::Connections), layout::BODY_TEXT))
                        .child(
                            Button::new("add-connection")
                                .secondary()
                                .small()
                                .icon(IconName::Plus)
                                .label(words.get(Text::AddConnection))
                                .disabled(!is_settled)
                                .on_click(move |_, _, cx| app::add_connection(id.clone(), cx)),
                        ),
                )
                .when(not_saved, |list| {
                    list.child(warning(words.get(Text::ConnectionsNotSaved), cx))
                })
                .child(
                    card(cx).p_0().child(
                        v_flex()
                            .id("connections")
                            .role(Role::List)
                            .aria_label(words.about(Text::ConnectionsForHost, &host.name))
                            .test_support()
                            .children((0..methods.len()).map(|place| {
                                Row {
                                    host,
                                    place,
                                    is_settled,
                                    words,
                                }
                                .element(cx)
                            })),
                    ),
                )
                .when(methods.len() > 1, |list| {
                    let key = if habits(cx).option_types_symbols {
                        "Option"
                    } else {
                        "Alt"
                    };
                    let how = words.get(Text::HowToOrder).replace("{key}", key);
                    list.child(note(&how, cx))
                }),
        )
        .children(backup::choices(host, is_settled, words, cx))
        .children(left.map(|left| left_on_host(left, words, cx)))
}

struct Row<'a> {
    host: &'a Host,
    place: usize,
    is_settled: bool,
    words: &'a Words,
}

impl Row<'_> {
    fn method(&self) -> &ConnectionMethod {
        &self.host.connections.all()[self.place]
    }

    fn id(&self, part: &str) -> ElementId {
        ElementId::Name(format!("{part}-{}", self.method().id.as_str()).into())
    }

    fn move_to(&self, place: Option<usize>) -> Option<Action> {
        let place = place.filter(|place| *place < self.host.connections.all().len())?;
        let (host, method) = (self.host.id.clone(), self.method().id.clone());
        let is_free = self.is_settled;
        is_free.then_some(Action::MoveConnection(host, method, place))
    }

    fn element(&self, cx: &App) -> AnyElement {
        let words = self.words;
        let connections = &self.host.connections;
        let shown = self.method();
        let (kind, name) = names(connections, self.place, words);
        let address = shown.address.as_deref();
        let is_current = connections.current().id == shown.id;
        let instead = host_uses(self.host, shown);
        let state = match (is_current, instead) {
            (_, Some(true)) => Some(Text::MethodUsedForNow),
            (true, Some(false)) => Some(Text::MethodChosen),
            (true, None) => Some(Text::MethodInUse),
            (false, _) => None,
        };
        let is_usable = self.is_settled && shown.removal.is_none();
        let is_leaving = shown.removal == Some(Removal::UnderWay);
        let label = match state {
            Some(state) => format!("{name}, {}", words.get(state)),
            None => name.clone(),
        };
        let up = self.move_to(self.place.checked_sub(1));
        let down = self.move_to(Some(self.place + 1));
        let place = self.place;
        let host = self.host.id.clone();
        let dropped_here = move |dragged: &Dragged, _: &mut Window, cx: &mut App| {
            if dragged.host == host && dragged.from != place {
                let (host, method) = (dragged.host.clone(), dragged.method.clone());
                app::apply_later(Action::MoveConnection(host, method, place), cx);
            }
        };
        let line = theme::color(Token::AccentText, cx);
        let dragged = Dragged {
            host: self.host.id.clone(),
            method: shown.id.clone(),
            from: self.place,
            name: name.clone().into(),
        };
        let is_movable = self.is_settled && connections.all().len() > 1;
        let named = h_flex()
            .id(self.id("drag-connection"))
            .test_support()
            .flex_1()
            .min_w_0()
            .gap(layout::WIDE_GAP)
            .when(is_movable, |named| {
                named
                    .cursor_grab()
                    .on_drag(dragged, |dragged, _, _, cx| {
                        cx.new(|_| DraggedName(dragged.name.clone()))
                    })
                    .child(
                        Icon::new(MoreIcons::GripVertical)
                            .small()
                            .flex_none()
                            .text_color(cx.theme().muted_foreground),
                    )
            })
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(layout::TIGHT_GAP)
                    .child(paragraph(&kind))
                    .children(address.map(|address| set_apart("address", note(address, cx))))
                    .children(shown.removal.map(|removal| match removal {
                        Removal::UnderWay => {
                            note(words.get(Text::RemovingHost), cx).into_any_element()
                        }
                        Removal::Failed => {
                            warning(words.get(Text::ConnectionNotRemoved), cx).into_any_element()
                        }
                    }))
                    .children(backup::trouble(self.host, &shown.id, words, cx)),
            );
        h_flex()
            .id(self.id("connection"))
            .key_context(ROW)
            .role(Role::ListItem)
            .aria_label(label)
            .aria_position_in_set(self.place + 1)
            .aria_size_of_set(connections.all().len())
            .test_support()
            .w_full()
            .gap(layout::GAP)
            .px(layout::CARD_INSET)
            .py(layout::WIDE_GAP)
            .border_t_1()
            .border_color(if self.place > 0 {
                cx.theme().border
            } else {
                transparent_black()
            })
            .drag_over::<Dragged>(move |row, dragged, _, _| {
                if dragged.from < place {
                    row.border_b_2().border_color(line)
                } else {
                    row.border_t_2().border_color(line)
                }
            })
            .on_drop(dropped_here)
            .on_action({
                let up = up.clone();
                move |_: &MoveUp, _, cx| up.iter().for_each(|up| app::apply_later(up.clone(), cx))
            })
            .on_action({
                let down = down.clone();
                move |_: &MoveDown, _, cx| {
                    down.iter()
                        .for_each(|down| app::apply_later(down.clone(), cx));
                }
            })
            .child(named)
            .children(state.map(|state| in_use(state, words, cx)))
            .when(!is_current, |row| {
                row.child(self.use_it(&name, is_usable, cx))
            })
            .child(self.menu(&name, up, down, is_leaving, cx))
            .into_any_element()
    }

    fn use_it(&self, name: &str, is_usable: bool, cx: &App) -> Button {
        let (host, method) = (self.host.id.clone(), self.method().id.clone());
        text_button(
            self.id("use-connection"),
            theme::color(Token::AccentText, cx),
            cx,
        )
        .flex_none()
        .label(self.words.get(Text::UseMethod))
        .accessibility_label(self.words.about(Text::UseNamedMethod, name))
        .disabled(!is_usable)
        .on_click(move |_, _, cx| {
            app::apply_later(Action::UseConnection(host.clone(), method.clone()), cx);
        })
    }

    fn menu(
        &self,
        name: &str,
        up: Option<Action>,
        down: Option<Action>,
        is_leaving: bool,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let words = *self.words;
        let host = self.host.clone();
        let method = self.method().id.clone();
        let is_paused = backup::is_paused(self.host, &method);
        let may_remove = self.host.status != HostStatus::Removing && !is_leaving;
        Button::new(self.id("connection-menu"))
            .ghost()
            .small()
            .flex_none()
            .icon(IconName::Ellipsis)
            .text_color(cx.theme().muted_foreground)
            .accessibility_label(words.about(Text::MoreForMethod, name))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                let moves = [(Text::MoveUp, up.clone()), (Text::MoveDown, down.clone())];
                let menu = moves.into_iter().fold(menu, |menu, (text, action)| {
                    menu.item(
                        PopupMenuItem::new(words.get(text))
                            .disabled(action.is_none())
                            .on_click(move |_, _, cx| {
                                action
                                    .iter()
                                    .for_each(|action| app::apply_later(action.clone(), cx));
                            }),
                    )
                });
                let (host, method) = (host.clone(), method.clone());
                let resume = Action::ResumeConnection(host.id.clone(), method.clone());
                let menu = menu.when(is_paused, |menu| {
                    menu.item(
                        PopupMenuItem::new(words.get(Text::ResumeMethod))
                            .on_click(move |_, _, cx| app::apply_later(resume.clone(), cx)),
                    )
                });
                menu.separator().item(
                    PopupMenuItem::new(words.get(Text::RemoveEllipsis))
                        .danger()
                        .disabled(!may_remove)
                        .on_click(move |_, window, cx| {
                            ask_to_remove_method(&host, &method, words, window, cx);
                        }),
                )
            })
    }
}

fn host_uses(host: &Host, method: &ConnectionMethod) -> Option<bool> {
    let instead = host.using_instead()?;
    Some(instead.id == method.id)
}

fn in_use(state: Text, words: &Words, cx: &App) -> Div {
    let shown = h_flex().flex_none().gap(layout::TIGHT_GAP).px(layout::GAP);
    if state == Text::MethodChosen {
        return shown
            .text_color(cx.theme().muted_foreground)
            .child(words.get(state));
    }
    shown
        .text_color(theme::color(Token::AccentText, cx))
        .child(Icon::new(IconName::Check).small())
        .child(words.get(state))
}

fn names(connections: &Connections, place: usize, words: &Words) -> (String, String) {
    let shown = &connections.all()[place];
    let kind = method(shown.kind, words);
    let Some(address) = &shown.address else {
        let before = connections.all()[..place].iter();
        let same = before.filter(|other| other.kind == shown.kind && other.address.is_none());
        let kind = match same.count() {
            0 => kind.to_owned(),
            count => format!("{kind} {}", count + 1),
        };
        return (kind.clone(), kind);
    };
    (kind.to_owned(), format!("{kind} · {address}"))
}

pub fn name_of(connections: &Connections, id: &ConnectionId, words: &Words) -> String {
    let mut methods = connections.all().iter();
    let place = methods.position(|method| method.id == *id);
    place.map_or_else(String::new, |place| names(connections, place, words).1)
}

fn ask_to_remove_method(
    host: &Host,
    id: &ConnectionId,
    words: Words,
    window: &mut Window,
    cx: &mut App,
) {
    let connections = &host.connections;
    let name = name_of(connections, id, &words);
    let about = |text| words.about(text, &name).replace("{host}", &host.name);
    if connections.is_last(id) {
        let title = words.about(Text::AskToRemove, &host.name);
        let told = about(Text::RemovingTheLastMethod);
        let remove = Action::RemoveHost(host.id.clone());
        return ask_to_remove(title, told, remove, words, window, cx);
    }
    let next = connections.next_without(id);
    let told = match next.filter(|_| connections.current().id == *id) {
        Some(next) => {
            let next = name_of(connections, &next.id, &words);
            about(Text::RemovingTheMethodInUse).replace("{next}", &next)
        }
        None => about(Text::RemovingAMethod),
    };
    let title = words.get(Text::AskToRemoveMethod).to_owned();
    let remove = Action::RemoveConnection(host.id.clone(), id.clone());
    ask_to_remove(title, told, remove, words, window, cx);
}

pub fn shown(state: &State) -> Option<&Host> {
    let shown = state.connections_shown.as_ref()?;
    state.hosts.iter().find(|host| host.id == *shown)
}
