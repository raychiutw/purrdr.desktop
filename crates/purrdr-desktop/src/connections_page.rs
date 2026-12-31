use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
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

use crate::controls::{ButtonLook as _, row_button};
use crate::host_status::method;
use crate::keys::{MoveDown, MoveUp};
use crate::menu::{Choice, Menu, opens_menu};
use crate::parts::{
    Words, ask_to_remove, bordered_card, card, heading, note, paragraph, set_apart, small_note,
    warning,
};
use crate::system::habits;
use crate::{app, backup, connection_test, edit_connection, layout, theme};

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

pub fn section(state: &State, host: &Host, words: &Words, cx: &App) -> Div {
    let methods = host.connections.all();
    let is_settled = is_settled(host);
    let not_saved = state.connections_not_saved.as_ref() == Some(&host.id);
    let id = host.id.clone();
    let tested = host.id.clone();
    v_flex()
        .w_full()
        .gap(layout::GAP)
        .child(
            h_flex()
                .w_full()
                .justify_between()
                .gap(layout::GAP)
                .child(
                    div()
                        .flex_1()
                        .child(heading(words.get(Text::Connections), layout::BODY_TEXT)),
                )
                .child(
                    Button::new("test-connection")
                        .plain(cx)
                        .small()
                        .label(words.get(Text::TestConnection))
                        .disabled(!is_settled)
                        .on_click(move |_, window, cx| {
                            connection_test::open(tested.clone(), window, cx);
                        }),
                )
                .child(
                    Button::new("add-connection")
                        .plain(cx)
                        .small()
                        .icon(IconName::Plus)
                        .label(words.asking(Text::AddConnection, cx))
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
        .children(backup::offer(host, words, cx))
        .when(methods.len() > 1, |list| {
            let key = if habits(cx).option_types_symbols {
                "Option"
            } else {
                "Alt"
            };
            let how = words.get(Text::HowToOrder).replace("{key}", key);
            list.child(note(&how, cx))
        })
}

pub fn is_settled(host: &Host) -> bool {
    !matches!(host.status, HostStatus::Removing | HostStatus::NotRemoved)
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
        let is_host_leaving = self.host.status == HostStatus::Removing;
        let removal = shown.removal.filter(|_| !is_host_leaving);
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
                    .children(address.map(|address| set_apart("address", small_note(address, cx))))
                    .children(removal.map(|removal| match removal {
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
        row_button(self.id("use-connection"), cx)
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
    ) -> AnyElement {
        let words = *self.words;
        let host = self.host.clone();
        let method = self.method().id.clone();
        let is_paused = backup::is_paused(self.host, &method);
        let may_edit = self.method().may_be_edited();
        let is_usable = self.is_settled && self.method().removal.is_none();
        let may_remove = self.host.status != HostStatus::Removing && !is_leaving;
        let button = Button::new(self.id("connection-menu"))
            .ghost()
            .small()
            .flex_none()
            .icon(IconName::Ellipsis)
            .text_color(cx.theme().muted_foreground)
            .accessibility_label(words.about(Text::MoreForMethod, name));
        let menu = move |_: &mut Window, cx: &mut App| {
            let moves = [(Text::MoveUp, up.clone()), (Text::MoveDown, down.clone())];
            let menu = if may_edit {
                let (host, method) = (host.id.clone(), method.clone());
                let choice = Choice::new(words.asking(Text::EditEllipsis, cx));
                let edit = choice.disabled(!is_usable).on_choose(move |window, cx| {
                    edit_connection::open(host.clone(), method.clone(), window, cx);
                });
                Menu::new().choice(edit).separator()
            } else {
                Menu::new()
            };
            let menu = moves.into_iter().fold(menu, |menu, (text, action)| {
                let choice = Choice::new(words.get(text)).disabled(action.is_none());
                menu.choice(choice.on_choose(move |_, cx| {
                    action
                        .iter()
                        .for_each(|action| app::apply_later(action.clone(), cx));
                }))
            });
            let (host, method) = (host.clone(), method.clone());
            let resume = Action::ResumeConnection(host.id.clone(), method.clone());
            let menu = if is_paused {
                let choice = Choice::new(words.get(Text::ResumeMethod));
                menu.choice(choice.on_choose(move |_, cx| app::apply_later(resume.clone(), cx)))
            } else {
                menu
            };
            menu.separator().choice(
                Choice::new(words.asking(Text::RemoveEllipsis, cx))
                    .destructive()
                    .disabled(!may_remove)
                    .on_choose(move |window, cx| {
                        ask_to_remove_method(&host, &method, words, window, cx);
                    }),
            )
        };
        opens_menu(button, Anchor::TopRight, menu, cx)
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
