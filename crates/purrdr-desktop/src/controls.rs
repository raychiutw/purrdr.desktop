use std::rc::Rc;

use gpui_kit::base::{
    Checkbox as BaseCheckbox, CheckboxIndicator, Switch as BaseSwitch, SwitchThumb, SwitchTrack,
    spring,
};
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox as LibraryCheckbox;
use gpui_kit::component::switch::Switch as LibrarySwitch;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex,
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Div, ElementId, FocusHandle, Hsla, SharedString, Window, px, relative,
};
use purrdr_desktop_core::Token;

use crate::parts::text_button;
use crate::system::habits;
use crate::{layout, theme};

type Turn = Rc<dyn Fn(bool, &mut Window, &mut App)>;

pub trait ButtonLook: Sized {
    fn plain(self, cx: &App) -> Self;
    fn main(self, cx: &App) -> Self;
    fn destructive(self, cx: &App) -> Self;
}

impl ButtonLook for Button {
    fn plain(self, cx: &App) -> Self {
        edged(self.secondary(), cx)
    }

    fn main(self, cx: &App) -> Self {
        edged(self.primary(), cx)
    }

    fn destructive(self, cx: &App) -> Self {
        edged(self.danger(), cx)
    }
}

pub fn row_button(id: impl Into<ElementId>, cx: &App) -> Button {
    if habits(cx).mac_look {
        Button::new(id).plain(cx).small()
    } else {
        text_button(id, theme::color(Token::AccentText, cx), cx)
    }
}

pub fn edged<E: Styled + FluentBuilder>(shown: E, cx: &App) -> E {
    shown.when(theme::needs(cx).more_contrast, |shown| {
        shown.border_1().border_color(cx.theme().muted_foreground)
    })
}

pub fn outlined<E: Styled + FluentBuilder>(shown: E, cx: &App) -> E {
    edged(shown.border_1().border_color(cx.theme().border), cx)
}

pub fn capsule<E: Styled + FluentBuilder>(shown: E, cx: &App) -> E {
    let shown = shown
        .rounded_full()
        .bg(theme::color(Token::CapsuleWash, cx))
        .border_1()
        .border_color(cx.theme().border);
    edged(shown, cx)
}

pub fn tool_group(buttons: impl IntoIterator<Item = Button>, cx: &App) -> Div {
    let group = h_flex().flex_none();
    if !habits(cx).mac_look {
        return group.children(buttons);
    }
    let buttons = buttons.into_iter().map(|button| in_tool_group(button, cx));
    capsule(group, cx).h(layout::TOOL_HEIGHT).children(buttons)
}

pub fn in_tool_group(button: Button, cx: &App) -> Button {
    if !habits(cx).mac_look {
        return button;
    }
    button
        .w(layout::TOOL_WIDTH)
        .h(layout::CONTROL_SIZE)
        .rounded_full()
        .text_color(cx.theme().foreground)
}

pub fn tool_group_of(tools: impl IntoIterator<Item = AnyElement>, cx: &App) -> Div {
    let group = h_flex().flex_none();
    let group = match habits(cx).mac_look {
        true => capsule(group, cx).h(layout::TOOL_HEIGHT),
        false => group,
    };
    group.children(tools)
}

pub fn tool_button(button: Button, cx: &App) -> Button {
    if !habits(cx).mac_look {
        return button.plain(cx).h(layout::CONTROL_SIZE);
    }
    capsule(button.ghost(), cx)
        .h(layout::TOOL_HEIGHT)
        .px(layout::CARD_INSET)
}

pub fn round_button(button: Button, is_on: bool, cx: &App) -> Button {
    let mac_look = habits(cx).mac_look;
    let button = if is_on {
        let (fill, text) = (Token::SelectedFill, Token::OnFill);
        let (fill, text) = (theme::color(fill, cx), theme::color(text, cx));
        let look = ButtonCustomVariant::new(cx).color(fill).foreground(text);
        edged(button.custom(look.hover(fill).active(fill)), cx).bg(fill)
    } else if mac_look {
        capsule(button.ghost(), cx).text_color(cx.theme().foreground)
    } else {
        let quiet = cx.theme().muted_foreground;
        button.ghost().text_color(quiet)
    };
    let button = button.flex_none().p_0();
    if mac_look {
        button.size(layout::SEARCH_HEIGHT).rounded_full()
    } else {
        button.size(layout::CONTROL_SIZE)
    }
}

fn fill(is_on: bool, is_disabled: bool, cx: &App) -> Hsla {
    let fill = if is_on {
        cx.theme().primary
    } else {
        cx.theme().switch
    };
    if is_disabled {
        fill.opacity(layout::DISABLED_ICON)
    } else {
        fill
    }
}

fn focus_of(id: &ElementId, window: &mut Window, cx: &mut App) -> (FocusHandle, bool) {
    let focus = window.use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle());
    let focus = focus.read(cx).clone();
    let is_reached = focus.is_focused(window) && window.last_input_was_keyboard();
    (focus, is_reached)
}

#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    name: SharedString,
    is_on: bool,
    is_small: bool,
    is_disabled: bool,
    turn: Turn,
}

impl Switch {
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        is_on: bool,
        turn: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            is_on,
            is_small: false,
            is_disabled: false,
            turn: Rc::new(turn),
        }
    }

    pub fn small(mut self) -> Self {
        self.is_small = true;
        self
    }

    pub fn disabled(mut self, is_disabled: bool) -> Self {
        self.is_disabled = is_disabled;
        self
    }

    fn drawn_by_us(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let (focus, is_reached) = focus_of(&self.id, window, cx);
        let (track, thumb) = if self.is_small {
            (layout::SMALL_SWITCH, layout::SMALL_SWITCH_THUMB)
        } else {
            (layout::SWITCH, layout::SWITCH_THUMB)
        };
        let inset = (track.height - thumb.height) / 2.;
        let end = track.width - thumb.width - inset * 2.;
        let motion = cx.theme().motion_tokens().spring_move;
        let place = spring(
            (self.id.clone(), "thumb"),
            if self.is_on { end } else { px(0.) },
            motion.with_travel(!self.is_disabled),
            window,
            cx,
        );
        let fill = fill(self.is_on, self.is_disabled, cx);
        let ring = cx.theme().ring;
        let turn = self.turn;
        BaseSwitch::new(self.id.clone())
            .checked(self.is_on)
            .disabled(self.is_disabled)
            .accessibility_label(self.name)
            .track_focus(&focus)
            .on_change(move |is_on, _, window, cx| turn(is_on, window, cx))
            .child(
                edged(
                    SwitchTrack::new((self.id, "track"))
                        .checked(self.is_on)
                        .relative()
                        .flex_none()
                        .w(track.width)
                        .h(track.height)
                        .rounded_full()
                        .bg(fill),
                    cx,
                )
                .when(is_reached, |track| track.border_2().border_color(ring))
                .child(
                    SwitchThumb::new(self.is_on)
                        .absolute()
                        .top(inset)
                        .left(inset + place)
                        .w(thumb.width)
                        .h(thumb.height)
                        .rounded_full()
                        .bg(cx.theme().switch_thumb),
                ),
            )
            .into_any_element()
    }
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if habits(cx).mac_look {
            return self.drawn_by_us(window, cx);
        }
        let turn = self.turn;
        let switch = LibrarySwitch::new(self.id)
            .checked(self.is_on)
            .disabled(self.is_disabled)
            .accessibility_label(self.name)
            .on_change(move |is_on, window, cx| turn(*is_on, window, cx));
        if self.is_small {
            switch.small().into_any_element()
        } else {
            switch.into_any_element()
        }
    }
}

#[derive(IntoElement)]
pub struct CheckBox {
    id: ElementId,
    name: SharedString,
    is_on: bool,
    is_disabled: bool,
    icon: Option<Icon>,
    picture: Option<AnyElement>,
    told: Option<AnyElement>,
    turn: Turn,
}

impl CheckBox {
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        is_on: bool,
        turn: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            is_on,
            is_disabled: false,
            icon: None,
            picture: None,
            told: None,
            turn: Rc::new(turn),
        }
    }

    pub fn disabled(mut self, is_disabled: bool) -> Self {
        self.is_disabled = is_disabled;
        self
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn picture(mut self, picture: impl IntoElement) -> Self {
        self.picture = Some(picture.into_any_element());
        self
    }

    pub fn told(mut self, told: impl IntoElement) -> Self {
        self.told = Some(told.into_any_element());
        self
    }

    fn drawn_by_us(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let (focus, is_reached) = focus_of(&self.id, window, cx);
        let fill = fill(self.is_on, self.is_disabled, cx);
        let (ring, quiet) = (cx.theme().ring, cx.theme().muted_foreground);
        let turn = self.turn;
        let mark = Icon::new(IconName::Check)
            .size(layout::CHECK_MARK)
            .text_color(cx.theme().primary_foreground);
        let indicator = CheckboxIndicator::new()
            .checked(self.is_on)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(layout::CHECK_BOX)
            .rounded(layout::CHECK_BOX_RADIUS)
            .bg(fill);
        BaseCheckbox::new(self.id)
            .checked(self.is_on)
            .disabled(self.is_disabled)
            .accessibility_label(self.name.clone())
            .track_focus(&focus)
            .on_change(move |_, _, window, cx| turn(!self.is_on, window, cx))
            .h_flex()
            .items_start()
            .gap(layout::GAP)
            .text_size(layout::BODY_TEXT)
            .when(self.is_disabled, |shown| shown.text_color(quiet))
            .child(
                edged(indicator, cx)
                    .when(is_reached, |shown| shown.border_2().border_color(ring))
                    .when(self.is_on, |shown| shown.child(mark)),
            )
            .children(self.icon.map(|icon| icon.flex_none().text_color(quiet)))
            .children(self.picture)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .line_height(relative(layout::CHECK_BOX_LINES))
                    .gap(layout::TIGHT_GAP)
                    .child(self.name)
                    .children(self.told),
            )
            .into_any_element()
    }
}

impl RenderOnce for CheckBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if habits(cx).mac_look {
            return self.drawn_by_us(window, cx);
        }
        let turn = self.turn;
        let shown = LibraryCheckbox::new(self.id)
            .checked(self.is_on)
            .disabled(self.is_disabled)
            .text_size(layout::BODY_TEXT)
            .on_change(move |is_on, window, cx| turn(*is_on, window, cx));
        let Some(picture) = self.picture else {
            let shown = shown.label(self.name).children(self.told);
            return shown.into_any_element();
        };
        let named = v_flex()
            .flex_1()
            .min_w_0()
            .gap(layout::TIGHT_GAP)
            .child(self.name.clone())
            .children(self.told);
        shown
            .accessibility_label(self.name)
            .child(
                h_flex()
                    .w_full()
                    .items_start()
                    .gap(layout::GAP)
                    .child(picture)
                    .child(named),
            )
            .into_any_element()
    }
}
