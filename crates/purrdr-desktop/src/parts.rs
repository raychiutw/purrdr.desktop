use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{
    Button, ButtonCustomVariant, ButtonVariant, ButtonVariants as _,
};
use gpui_kit::component::dialog::DialogButtonProps;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Selectable as _, Sizable as _, TitleBar,
    WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClipboardItem, Div, ElementId, FocusHandle, FontWeight, Hsla, Pixels, Role,
    SharedString, Stateful, Svg, Task, TitlebarOptions, Window, WindowDecorations, WindowOptions,
    div, svg, transparent_black,
};
use purrdr_desktop_core::{
    Action, Host, Language, LeftOnHost, PaletteMode, SettingsTrouble, State, Text, Token,
};

use crate::system::habits;
use crate::{app, assets, layout, theme};

pub const PAIR: &str = "purrdr pair --computer";
pub const UPDATE: &str = "purrdr update";
pub const START: &str = "purrdr install --yes";
pub const STATUS: &str = "purrdr status";
pub const HTTPS_STATUS: &str = "purrdr https status";
const DEVICES: &str = "purrdr devices";
const SHOWS_COPIED: Duration = Duration::from_secs(2);

#[derive(Clone, Copy)]
pub struct Words(pub Language);

impl Words {
    pub fn get(&self, text: Text) -> &'static str {
        text.in_language(self.0)
    }

    pub fn about(&self, text: Text, name: &str) -> String {
        self.get(text).replace("{name}", name)
    }
}

pub fn heading(text: &str, size: Pixels) -> impl IntoElement + use<> {
    words(text, Role::Heading, size, None)
}

pub fn note(text: &str, cx: &App) -> impl IntoElement + use<> {
    let color = cx.theme().muted_foreground;
    words(text, Role::Label, layout::BODY_TEXT, Some(color))
}

pub fn small_note(text: &str, cx: &App) -> impl IntoElement + use<> {
    let color = cx.theme().muted_foreground;
    words(text, Role::Label, layout::SMALL_TEXT, Some(color))
}

pub fn paragraph(text: &str) -> impl IntoElement + use<> {
    words(text, Role::Label, layout::BODY_TEXT, None)
}

pub fn warning(text: &str, cx: &App) -> impl IntoElement + use<> {
    words(
        text,
        Role::Label,
        layout::BODY_TEXT,
        Some(cx.theme().danger),
    )
}

fn words(text: &str, role: Role, size: Pixels, color: Option<Hsla>) -> impl IntoElement + use<> {
    let text = SharedString::from(text.to_owned());
    labelled(text.clone(), role, text.clone())
        .text_size(size)
        .when(role == Role::Heading, |this| {
            this.font_weight(FontWeight::SEMIBOLD)
        })
        .when_some(color, |this, color| this.text_color(color))
        .child(text)
}

pub fn labelled(
    id: impl Into<ElementId>,
    role: Role,
    label: SharedString,
) -> impl ParentElement + Styled + IntoElement {
    div().id(id).role(role).aria_label(label).test_support()
}

pub fn set_apart(id: impl Into<ElementId>, child: impl IntoElement) -> Stateful<Div> {
    div().id(id).child(child)
}

type TextToCopy = Rc<dyn Fn(&App) -> Option<String>>;

#[derive(Clone, Copy, PartialEq)]
pub enum CopyLook {
    OnHover,
    Beside(&'static str),
    InCommand,
}

#[derive(IntoElement, Clone)]
pub struct CopyButton {
    id: ElementId,
    name: &'static str,
    copied: &'static str,
    look: CopyLook,
    text: TextToCopy,
}

struct Copying {
    focus: FocusHandle,
    copied: Option<Task<()>>,
}

impl CopyButton {
    pub fn new(
        id: impl Into<ElementId>,
        name: Text,
        look: CopyLook,
        words: &Words,
        text: impl Fn(&App) -> Option<String> + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            name: words.get(name),
            copied: words.get(Text::Copied),
            look,
            text: Rc::new(text),
        }
    }
}

impl RenderOnce for CopyButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| Copying {
            focus: cx.focus_handle(),
            copied: None,
        });
        let focus = state.read(cx).focus.clone();
        let reached = focus.is_focused(window) && window.last_input_was_keyboard();
        let copied = state.read(cx).copied.is_some();
        let said = |name| if copied { self.copied } else { name };
        let name = said(self.name);
        let text = self.text;
        let button = Button::new(self.id)
            .track_focus(&focus)
            .flex_none()
            .icon(if copied {
                IconName::Check
            } else {
                IconName::Copy
            })
            .accessibility_label(name)
            .on_click(move |_, _, cx| {
                let Some(text) = text(cx) else {
                    return;
                };
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                state.update(cx, |state, cx| {
                    let shown = cx.background_executor().timer(SHOWS_COPIED);
                    state.copied = Some(cx.spawn(async move |state, cx| {
                        shown.await;
                        state
                            .update(cx, |state, cx| {
                                state.copied = None;
                                cx.notify();
                            })
                            .ok();
                    }));
                    cx.notify();
                });
            });
        let button = match self.look {
            CopyLook::OnHover => button
                .ghost()
                .small()
                .text_color(cx.theme().muted_foreground)
                .tooltip(name)
                .when(!reached, |button| {
                    button
                        .opacity(0.)
                        .group_hover("message", |button| button.opacity(1.))
                }),
            CopyLook::Beside(label) => button
                .ghost()
                .small()
                .text_color(theme::color(Token::AccentText, cx))
                .label(said(label)),
            CopyLook::InCommand => button.secondary().label(name),
        };
        div().flex_none().child(button)
    }
}

#[derive(IntoElement)]
pub struct Command {
    line: &'static str,
    copy: CopyButton,
}

impl Command {
    pub fn new(id: &'static str, line: &'static str, words: &Words) -> Self {
        let text = move |_: &App| Some(line.to_owned());
        Self {
            line,
            copy: CopyButton::new(id, Text::Copy, CopyLook::InCommand, words, text),
        }
    }
}

impl RenderOnce for Command {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        h_flex()
            .w_full()
            .justify_between()
            .gap(layout::GAP)
            .p(layout::COMMAND_INSET)
            .pl(layout::WIDE_GAP)
            .rounded(layout::CARD_RADIUS)
            .border_1()
            .border_color(cx.theme().border)
            .bg(theme::color(Token::Page, cx))
            .child(
                div()
                    .min_w_0()
                    .font_family(cx.theme().mono_font_family.clone())
                    .child(paragraph(self.line)),
            )
            .child(self.copy)
    }
}

pub fn notices(state: &State, words: &Words, cx: &App) -> Vec<Div> {
    let trouble = state.settings_trouble.as_ref();
    let left = state.left_on_host.as_ref();
    let trouble = trouble.map(|trouble| settings_trouble(trouble, words, cx));
    let left = left.map(|left| left_on_host(left, words, cx));
    trouble.into_iter().chain(left).collect()
}

pub fn settings_trouble(trouble: &SettingsTrouble, words: &Words, cx: &App) -> Div {
    let text = match trouble {
        SettingsTrouble::Damaged { kept_as } => words.about(Text::SettingsDamaged, kept_as),
        SettingsTrouble::Unreadable => words.get(Text::SettingsUnreadable).to_owned(),
    };
    let (id, dismiss) = ("dismiss-settings-trouble", Action::DismissSettingsTrouble);
    notice(&text, None, id, dismiss, words, cx)
}

pub fn left_on_host(left: &LeftOnHost, words: &Words, cx: &App) -> Div {
    let text = match &left.name {
        Some(name) => words.about(Text::HostMayRemember, name),
        None => words.get(Text::SomeHostMayRemember).to_owned(),
    };
    let command = Command::new("devices-command", DEVICES, words);
    let (id, dismiss) = ("dismiss-left-on-host", Action::DismissLeftOnHost);
    notice(&text, Some(command), id, dismiss, words, cx)
}

fn notice(
    text: &str,
    command: Option<Command>,
    id: &'static str,
    dismiss: Action,
    words: &Words,
    cx: &App,
) -> Div {
    bordered_card(cx)
        .flex_none()
        .child(paragraph(text))
        .children(command)
        .child(
            h_flex().justify_end().child(
                Button::new(id)
                    .outline()
                    .label(words.get(Text::GotIt))
                    .on_click(move |_, _, cx| app::apply_later(dismiss.clone(), cx)),
            ),
        )
}

pub fn paw(size: Pixels) -> Svg {
    svg()
        .path(assets::PAW)
        .size(size)
        .flex_none()
        .text_color(theme::color_in(PaletteMode::Light, Token::Accent))
}

pub fn window_options() -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            traffic_light_position: Some(layout::TRAFFIC_LIGHTS),
            ..TitleBar::title_bar_options()
        }),
        window_decorations: Some(WindowDecorations::Client),
        ..TitleBar::window_options()
    }
}

pub fn title_bar(content: impl IntoElement, cx: &App) -> TitleBar {
    TitleBar::new()
        .h(layout::TITLE_BAR_HEIGHT)
        .pl(habits(cx).title_bar_start)
        .bg(transparent_black())
        .border_b_0()
        .child(content)
}

pub fn over_the_top(title_bar: TitleBar) -> Div {
    div().absolute().top_0().left_0().right_0().child(title_bar)
}

pub fn title_bar_button(
    id: &'static str,
    icon: impl Into<Icon>,
    label: &'static str,
    cx: &App,
) -> Button {
    Button::new(id)
        .ghost()
        .size(layout::CONTROL_SIZE)
        .p_0()
        .icon(icon)
        .text_color(cx.theme().muted_foreground)
        .accessibility_label(label)
}

pub fn text_button(id: impl Into<ElementId>, color: Hsla, cx: &App) -> Button {
    let pressed = theme::color(Token::PressedWash, cx);
    Button::new(id).small().custom(
        ButtonCustomVariant::new(cx)
            .foreground(color)
            .hover(pressed)
            .active(pressed),
    )
}

pub fn try_again(id: impl Into<ElementId>, host: &Host, words: &Words, cx: &App) -> Button {
    let id_to_try = host.id.clone();
    text_button(id, theme::color(Token::AccentText, cx), cx)
        .flex_none()
        .label(words.get(Text::TryAgain))
        .accessibility_label(words.about(Text::TryHostAgain, &host.name))
        .on_click(move |_, _, cx| {
            app::apply_later(Action::TryHostAgain(id_to_try.clone()), cx);
        })
}

pub fn ask_to_remove(
    title: String,
    told: String,
    remove: Action,
    words: Words,
    window: &mut Window,
    cx: &mut App,
) {
    window.open_alert_dialog(cx, move |dialog, _, cx| {
        let remove = remove.clone();
        dialog
            .title(title.clone())
            .description(paragraph(&told))
            .width(layout::DIALOG_WIDTH)
            .centered()
            .confirm()
            .button_props(
                DialogButtonProps::default()
                    .cancel_text(words.get(Text::Cancel))
                    .ok_text(words.get(Text::Remove))
                    .cancel_variant(ButtonVariant::Secondary)
                    .ok_variant(ButtonVariant::Custom(
                        ButtonCustomVariant::new(cx)
                            .color(cx.theme().secondary)
                            .foreground(cx.theme().danger)
                            .hover(cx.theme().secondary_hover)
                            .active(cx.theme().secondary_active),
                    )),
            )
            .on_ok(move |_, _, cx| {
                app::apply_later(remove.clone(), cx);
                true
            })
    });
}

pub fn sidebar(cx: &App) -> Div {
    v_flex()
        .h_full()
        .bg(cx.theme().sidebar)
        .pt(layout::TITLE_BAR_HEIGHT)
}

pub fn sidebar_row(
    id: &'static str,
    icon: impl Into<Icon>,
    label: &'static str,
    selected: bool,
    window_active: bool,
    cx: &App,
) -> Button {
    let (fill, text, icon_color) = match (selected, window_active) {
        (true, true) => {
            let text = theme::color(Token::OnFill, cx);
            (Some(theme::color(Token::SelectedFill, cx)), text, text)
        }
        (true, false) => (
            Some(cx.theme().sidebar_accent),
            cx.theme().foreground,
            theme::color(Token::AccentText, cx),
        ),
        (false, _) => (
            None,
            cx.theme().foreground,
            theme::color(Token::AccentText, cx),
        ),
    };
    Button::new(id)
        .ghost()
        .w_full()
        .h(layout::SIDEBAR_ROW_HEIGHT)
        .rounded(layout::CONTROL_RADIUS)
        .accessibility_label(label)
        .child(
            h_flex()
                .w_full()
                .gap(layout::GAP)
                .when(selected, |row| row.font_weight(FontWeight::SEMIBOLD))
                .child(icon.into().text_color(icon_color))
                .child(label),
        )
        .selected(selected)
        .text_color(text)
        .when_some(fill, |row, fill| row.bg(fill))
}

pub fn card(cx: &App) -> Div {
    div()
        .w_full()
        .p(layout::CARD_INSET)
        .rounded(layout::CARD_RADIUS)
        .bg(cx.theme().group_box)
}

pub fn explained(
    icon: IconName,
    color: Hsla,
    title: Text,
    told: Text,
    next: Option<Button>,
    words: &Words,
    cx: &App,
) -> Div {
    let icon = Icon::new(icon).flex_none().mt(layout::TIGHT_GAP);
    card(cx).child(
        h_flex()
            .items_start()
            .gap(layout::WIDE_GAP)
            .child(icon.text_color(color))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .items_start()
                    .gap(layout::GAP)
                    .child(heading(words.get(title), layout::BODY_TEXT))
                    .child(note(words.get(told), cx))
                    .children(next),
            ),
    )
}

pub fn bordered_card(cx: &App) -> Div {
    card(cx)
        .flex()
        .flex_col()
        .gap(layout::WIDE_GAP)
        .border_1()
        .border_color(cx.theme().border)
}

pub fn continue_button(id: &'static str, is_empty: bool, words: &Words, cx: &App) -> Button {
    Button::new(id)
        .primary()
        .label(words.get(Text::Continue))
        .when(is_empty, |button| {
            button
                .bg(theme::color(Token::DisabledFill, cx))
                .text_color(cx.theme().muted_foreground)
        })
        .disabled(is_empty)
}

pub fn row(name: &'static str, control: AnyElement) -> Div {
    h_flex()
        .w_full()
        .justify_between()
        .gap(layout::WIDE_GAP)
        .child(name)
        .child(control)
}
