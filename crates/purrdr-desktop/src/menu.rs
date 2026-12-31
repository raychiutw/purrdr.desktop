use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::base::ElementExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{ContextMenuExt, DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    Action, Anchor, AnyElement, App, Bounds, ElementId, FocusHandle, MouseButton, Pixels,
    SharedString, Window, div, px,
};

use purrdr_desktop_core::Token;

use crate::controls::{ButtonLook as _, edged};
use crate::system::habits;
use crate::system_panels::{MenuLine, MenuPlace, panels};
use crate::{layout, theme};

type Choose = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct Picture {
    pub icon: Icon,
    pub symbol: &'static str,
    pub shows_new_keys: bool,
}

pub struct Choice {
    name: SharedString,
    detail: Option<SharedString>,
    mark: Option<SharedString>,
    picture: Option<Box<Picture>>,
    is_checked: bool,
    is_disabled: bool,
    is_destructive: bool,
    action: Option<Box<dyn Action>>,
    choose: Option<Choose>,
}

pub const MENU_DETAIL: Token = Token::InkPlaceholder;

impl Choice {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            detail: None,
            mark: None,
            picture: None,
            is_checked: false,
            is_disabled: false,
            is_destructive: false,
            action: None,
            choose: None,
        }
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn mark(mut self, mark: impl Into<SharedString>) -> Self {
        self.mark = Some(mark.into());
        self
    }

    pub fn picture(mut self, picture: Picture) -> Self {
        self.picture = Some(Box::new(picture));
        self
    }

    pub fn checked(mut self, is_checked: bool) -> Self {
        self.is_checked = is_checked;
        self
    }

    pub fn disabled(mut self, is_disabled: bool) -> Self {
        self.is_disabled = is_disabled;
        self
    }

    pub fn destructive(mut self) -> Self {
        self.is_destructive = true;
        self
    }

    pub fn action(mut self, action: impl Action) -> Self {
        self.action = Some(Box::new(action));
        self
    }

    pub fn on_choose(mut self, choose: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.choose = Some(Rc::new(choose));
        self
    }

    fn line(&self) -> MenuLine {
        if let Some(picture) = &self.picture {
            return MenuLine::Pictured {
                name: self.name.to_string(),
                symbol: picture.symbol,
                shows_new_keys: picture.shows_new_keys,
                is_disabled: self.is_disabled,
            };
        }
        MenuLine::Choice {
            name: self.name.to_string(),
            detail: self.detail.as_ref().map(ToString::to_string),
            mark: self.mark.as_ref().map(ToString::to_string),
            is_checked: self.is_checked,
            is_disabled: self.is_disabled,
        }
    }

    fn popup_item(self) -> PopupMenuItem {
        let item = match (self.detail, self.mark) {
            (None, None) => PopupMenuItem::new(self.name),
            (None, Some(mark)) => {
                let label = format!("{}, {mark}", self.name);
                let name = self.name;
                PopupMenuItem::element(move |_, cx| {
                    h_flex()
                        .w_full()
                        .justify_between()
                        .gap(layout::PAGE_INSET)
                        .child(name.clone())
                        .child(
                            div()
                                .text_color(theme::color(MENU_DETAIL, cx))
                                .child(mark.clone()),
                        )
                })
                .accessibility_label(label)
            }
            (Some(detail), _) => {
                let label = format!("{}, {detail}", self.name);
                let name = self.name;
                PopupMenuItem::element(move |_, cx| {
                    let quiet = theme::color(MENU_DETAIL, cx);
                    v_flex().py(layout::TIGHT_GAP).child(name.clone()).child(
                        div()
                            .text_size(layout::SMALL_TEXT)
                            .text_color(quiet)
                            .child(detail.clone()),
                    )
                })
                .accessibility_label(label)
            }
        };
        item.when_some(self.picture, |item, picture| item.icon(picture.icon))
            .checked(self.is_checked)
            .disabled(self.is_disabled)
            .when(self.is_destructive, PopupMenuItem::danger)
            .when_some(self.action, PopupMenuItem::action)
            .when_some(self.choose, |item, choose| {
                item.on_click(move |_, window, cx| choose(window, cx))
            })
    }
}

enum Line {
    Choice(Choice),
    Heading(SharedString),
    Separator,
}

#[derive(Default)]
pub struct Menu {
    lines: Vec<Line>,
    acts_on: Option<FocusHandle>,
    least_width: Option<Pixels>,
}

impl Menu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn choice(mut self, choice: Choice) -> Self {
        self.lines.push(Line::Choice(choice));
        self
    }

    pub fn heading(mut self, name: impl Into<SharedString>) -> Self {
        self.lines.push(Line::Heading(name.into()));
        self
    }

    pub fn separator(mut self) -> Self {
        self.lines.push(Line::Separator);
        self
    }

    pub fn acts_on(mut self, focus: FocusHandle) -> Self {
        self.acts_on = Some(focus);
        self
    }

    pub fn min_w(mut self, width: Pixels) -> Self {
        self.least_width = Some(width);
        self
    }

    fn fill(self, menu: PopupMenu, window: &Window) -> PopupMenu {
        let menu = fits_window(menu, window)
            .when_some(self.acts_on, PopupMenu::action_context)
            .when_some(self.least_width, PopupMenu::min_w);
        self.lines.into_iter().fold(menu, |menu, line| match line {
            Line::Choice(choice) => menu.item(choice.popup_item()),
            Line::Heading(name) => menu.label(name),
            Line::Separator => menu.separator(),
        })
    }

    fn show(self, place: MenuPlace, window: &mut Window, cx: &mut App) {
        let lines = self.lines.iter().map(|line| match line {
            Line::Choice(choice) => choice.line(),
            Line::Heading(name) => MenuLine::Heading(name.to_string()),
            Line::Separator => MenuLine::Separator,
        });
        let lines: Vec<_> = lines.collect();
        let place = MenuPlace {
            least_width: self.least_width.unwrap_or(place.least_width),
            ..place
        };
        let picked = panels(cx).menu(&lines, place, window);
        window
            .spawn(cx, async move |cx| {
                let picked = picked.recv().await.ok();
                cx.update(|window, cx| {
                    if let Some(picked) = picked {
                        self.choose(picked, window, cx);
                    }
                    window.refresh();
                })
                .ok();
            })
            .detach();
    }

    fn choose(&self, picked: usize, window: &mut Window, cx: &mut App) {
        let Some(Line::Choice(choice)) = self.lines.get(picked) else {
            return;
        };
        if let Some(choose) = &choice.choose {
            choose(window, cx);
        }
        if let Some(action) = &choice.action {
            match &self.acts_on {
                Some(focus) => focus.dispatch_action(&**action, window, cx),
                None => window.dispatch_action(action.boxed_clone(), cx),
            }
        }
    }
}

pub fn fits_window(menu: PopupMenu, window: &Window) -> PopupMenu {
    let height = window.viewport_size().height - layout::AROUND_MENU;
    menu.max_h(height).scrollable(true)
}

pub fn opens_menu(
    button: Button,
    anchor: Anchor,
    menu: impl Fn(&mut Window, &mut App) -> Menu + 'static,
    cx: &App,
) -> AnyElement {
    if !habits(cx).uses_system_panels {
        return button
            .dropdown_menu_with_anchor(anchor, move |popup, window, cx| {
                menu(window, cx).fill(popup, window)
            })
            .into_any_element();
    }
    opens_system_menu(button, menu, |bounds| MenuPlace {
        at: bounds.bottom_left(),
        puts_checked_there: false,
        opens_above: false,
        least_width: px(0.),
    })
}

pub fn opens_menu_above(
    button: Button,
    menu: impl Fn(&mut Window, &mut App) -> Menu + 'static,
    cx: &App,
) -> AnyElement {
    if !habits(cx).uses_system_panels {
        return opens_menu(button, Anchor::BottomLeft, menu, cx);
    }
    opens_system_menu(button, menu, |bounds| MenuPlace {
        at: bounds.origin,
        puts_checked_there: false,
        opens_above: true,
        least_width: px(0.),
    })
}

fn opens_system_menu(
    button: Button,
    menu: impl Fn(&mut Window, &mut App) -> Menu + 'static,
    place: impl Fn(Bounds<Pixels>) -> MenuPlace + 'static,
) -> AnyElement {
    let bounds = Rc::new(Cell::new(Bounds::default()));
    let drawn = bounds.clone();
    div()
        .relative()
        .flex_none()
        .child(button.on_click(move |_, window, cx| {
            menu(window, cx).show(place(bounds.get()), window, cx);
        }))
        .on_prepaint(move |bounds, _, _| drawn.set(bounds))
        .into_any_element()
}

pub fn pop_up_button(
    id: impl Into<ElementId>,
    label: String,
    shown: impl Into<SharedString>,
    is_disabled: bool,
    menu: impl Fn(&mut Window, &mut App) -> Menu + 'static,
    cx: &App,
) -> AnyElement {
    let shown = shown.into();
    let button = Button::new(id)
        .small()
        .accessibility_label(label)
        .disabled(is_disabled);
    if !habits(cx).uses_system_panels {
        let button = button
            .plain(cx)
            .h(layout::CONTROL_SIZE)
            .label(shown)
            .dropdown_caret(true);
        return opens_menu(button, Anchor::TopRight, menu, cx);
    }
    let arrows = Icon::new(IconName::ChevronsUpDown).size(layout::POP_UP_ARROWS);
    let button = button.ghost().h(layout::POP_UP_HEIGHT).px(px(0.)).child(
        h_flex().gap(layout::POP_UP_GAP).child(shown).child(
            edged(
                h_flex()
                    .flex_none()
                    .justify_center()
                    .size(layout::POP_UP_CIRCLE)
                    .rounded_full()
                    .bg(theme::color(Token::PressedWash, cx)),
                cx,
            )
            .child(arrows),
        ),
    );
    opens_system_menu(button, menu, |bounds| MenuPlace {
        at: bounds.origin,
        puts_checked_there: true,
        opens_above: false,
        least_width: bounds.size.width,
    })
}

pub fn has_context_menu(
    shown: impl ContextMenuExt + IntoElement + 'static,
    menu: impl Fn(&mut Window, &mut App) -> Menu + 'static,
    cx: &App,
) -> AnyElement {
    if !habits(cx).uses_system_panels {
        return shown
            .context_menu(move |popup, window, cx| menu(window, cx).fill(popup, window))
            .into_any_element();
    }
    shown
        .on_mouse_down(MouseButton::Right, move |event, window, cx| {
            let place = MenuPlace {
                at: event.position,
                puts_checked_there: false,
                opens_above: false,
                least_width: px(0.),
            };
            menu(window, cx).show(place, window, cx);
        })
        .into_any_element()
}
