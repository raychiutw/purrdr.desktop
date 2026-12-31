use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Selectable as _, Sizable as _, TitleBar,
    h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClipboardItem, Div, ElementId, FocusHandle, FontWeight, Hsla, Pixels, Role,
    SharedString, Stateful, Svg, Task, TitlebarOptions, Window, WindowDecorations, WindowOptions,
    div, svg, transparent_black,
};
use purrdr_desktop_core::{
    Action, Counted, Host, Language, LeftOnHost, PaletteMode, Reloading, RunningElsewhere,
    SettingsTrouble, State, Text, Token, VersionGap, Viewer, listed,
};

use crate::controls::{ButtonLook as _, Switch, edged};
use crate::host_status::trouble_mark;
use crate::material::sidebar_fill;
use crate::system::{habits, running};
use crate::system_panels::Question;
use crate::{app, assets, layout, theme};

pub const PAIR: &str = "purrdr pair --computer";
pub const UPDATE: &str = "purrdr update";
pub const START: &str = "purrdr install --yes";
pub const STATUS: &str = "purrdr status";
pub const UNINSTALL: &str = "purrdr uninstall";
pub const HTTPS_STATUS: &str = "purrdr https status";
const DEVICES: &str = "purrdr devices";
const SHOWS_COPIED: Duration = Duration::from_secs(2);

#[derive(Clone, Copy)]
pub struct Words(pub Language);

impl Words {
    pub fn version_gap(self, gap: Option<&VersionGap>, told: Text, unknown: Text) -> String {
        match gap {
            Some(gap) => self
                .get(told)
                .replace("{needed}", &gap.needed)
                .replace("{now}", &gap.now),
            None => self.get(unknown).to_owned(),
        }
    }

    pub fn service_is_old(self, name: &str, gap: Option<&VersionGap>) -> String {
        let (told, unknown) = (Text::HostServiceNeedsVersion, Text::HostServiceIsOld);
        self.version_gap(gap, told, unknown).replace("{name}", name)
    }

    pub fn get(&self, text: Text) -> &'static str {
        text.in_language(self.0)
    }

    pub fn asking(&self, text: Text, cx: &App) -> String {
        running(cx).writes(text, self.0)
    }

    pub fn copying(&self, text: Text, cx: &App) -> String {
        running(cx).writes(text, self.0)
    }

    pub fn about(&self, text: Text, name: &str) -> String {
        self.get(text).replace("{name}", name)
    }

    pub fn counted(&self, text: Text, count: impl ToString) -> String {
        self.get(text).replace("{count}", &count.to_string())
    }

    pub fn one_after_another(&self, first: &str, next: &str) -> String {
        match self.0 {
            Language::English => format!("{first} {next}"),
            Language::TraditionalChinese => format!("{first}{next}"),
        }
    }

    pub fn sentences(&self, all: impl IntoIterator<Item = String>) -> String {
        let told = all.into_iter();
        let told = told.reduce(|told, next| self.one_after_another(&told, &next));
        told.unwrap_or_default()
    }

    pub fn one_or_more(&self, one: Text, more: Text, count: impl TryInto<u64>) -> String {
        match count.try_into().unwrap_or(u64::MAX) {
            1 => self.get(one).to_owned(),
            count => self.counted(more, count),
        }
    }

    pub fn work_elsewhere(&self, work: RunningElsewhere) -> String {
        let counted = [
            (
                Text::OneBackgroundAgent,
                Text::BackgroundAgentCount,
                work.agents,
            ),
            (
                Text::OneBackgroundCommand,
                Text::BackgroundCommandCount,
                work.commands,
            ),
            (
                Text::OneOtherBackgroundWork,
                Text::OtherBackgroundWorkCount,
                work.others,
            ),
        ];
        let counted = counted.into_iter().filter(|(.., count)| *count > 0);
        let counted: Vec<_> = counted
            .map(|(one, more, count)| self.one_or_more(one, more, count))
            .collect();
        counted.join(match self.0 {
            Language::English => ", ",
            Language::TraditionalChinese => "、",
        })
    }

    pub fn bots(&self, count: u64) -> String {
        self.one_or_more(Text::OneBot, Text::BotCount, count)
    }

    pub fn held(&self, held: Counted) -> String {
        let files = self.one_or_more(Text::OneChangedFile, Text::ChangedFileCount, held.files);
        let folders = self.one_or_more(Text::OneFolder, Text::ManyFolders, held.folders);
        match (held.files, held.folders) {
            (_, 0) => files,
            (0, _) => folders,
            _ => self
                .get(Text::FilesAndFolders)
                .replace("{files}", &files)
                .replace("{folders}", &folders),
        }
    }

    pub fn files(&self, count: usize) -> String {
        self.one_or_more(Text::OneChangedFile, Text::ChangedFileCount, count)
    }

    pub fn comments(&self, count: usize) -> String {
        self.one_or_more(Text::OneComment, Text::CommentCount, count)
    }
}

pub fn device_name<'a>(name: &'a str, words: &Words) -> &'a str {
    match name {
        "" => words.get(Text::UnnamedDevice),
        name => name,
    }
}

pub fn heading(text: &str, size: Pixels) -> impl IntoElement + use<> {
    words(text, Role::Heading, size, None)
}

pub fn note(text: &str, cx: &App) -> impl IntoElement + use<> {
    let color = cx.theme().muted_foreground;
    words(text, Role::Label, layout::BODY_TEXT, Some(color))
}

pub fn switch(
    id: &'static str,
    name: Text,
    is_on: bool,
    action: fn(bool) -> Action,
    words: &Words,
) -> Switch {
    Switch::new(id, words.get(name), is_on, move |is_on, _, cx| {
        app::apply_later(action(is_on), cx);
    })
}

pub fn choice(name: Text, told: Text, switch: Switch, words: &Words, cx: &App) -> Div {
    told_choice(name, words.get(told), switch, words, cx)
}

pub fn told_choice(name: Text, told: &str, switch: Switch, words: &Words, cx: &App) -> Div {
    h_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .px(layout::WIDE_GAP)
        .py(layout::GAP)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(words.get(name))
                .child(small_note(told, cx)),
        )
        .child(div().flex_none().child(switch))
}

pub fn small_note(text: &str, cx: &App) -> impl IntoElement + use<> {
    let color = cx.theme().muted_foreground;
    words(text, Role::Label, layout::SMALL_TEXT, Some(color))
}

pub fn small_status(text: &str, cx: &App) -> impl IntoElement + use<> {
    let color = cx.theme().muted_foreground;
    words(text, Role::Status, layout::SMALL_TEXT, Some(color))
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

pub fn small_trouble(text: &str, cx: &App) -> impl IntoElement + use<> {
    let color = cx.theme().danger;
    h_flex()
        .w_full()
        .items_start()
        .gap(layout::TAG_GAP)
        .child(trouble_mark(cx).mt(layout::TIGHT_GAP))
        .child(div().flex_1().min_w_0().child(words(
            text,
            Role::Label,
            layout::SMALL_TEXT,
            Some(color),
        )))
}

pub fn reason(text: &str, cx: &App) -> impl IntoElement + use<> {
    h_flex()
        .w_full()
        .items_start()
        .gap(layout::GAP)
        .child(
            Icon::new(IconName::TriangleAlert)
                .small()
                .flex_none()
                .text_color(theme::color(Token::StatusNeedsYou, cx)),
        )
        .child(div().flex_1().min_w_0().child(paragraph(text)))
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

pub fn reloading(words: &Words, cx: &App) -> impl IntoElement + use<> {
    labelled("reloading", Role::Status, words.get(Text::Reloading).into())
        .flex_none()
        .child(Spinner::new().small().color(cx.theme().muted_foreground))
}

pub fn chat_place(place: SharedString, is_reloading: bool, words: &Words, cx: &App) -> AnyElement {
    if !is_reloading {
        return labelled("chat-place", Role::Label, place.clone())
            .truncate()
            .text_size(layout::SMALL_TEXT)
            .text_color(cx.theme().muted_foreground)
            .child(place)
            .into_any_element();
    }
    let text = SharedString::from(words.get(Text::ReloadingEllipsis));
    let color = cx.theme().muted_foreground;
    labelled("chat-reloading", Role::Status, text.clone())
        .flex()
        .items_center()
        .gap(layout::TAG_GAP)
        .text_size(layout::SMALL_TEXT)
        .text_color(color)
        .child(Spinner::new().xsmall().color(color))
        .child(text)
        .into_any_element()
}

pub fn takes_long(state: &State, viewer: &Viewer) -> bool {
    let view = state.view(viewer);
    let reloading = view.and_then(|view| view.conversation.reloading());
    reloading == Some(Reloading::TakesLong)
}

pub fn set_apart(id: impl Into<ElementId>, child: impl IntoElement) -> Stateful<Div> {
    div().id(id).child(child)
}

type TextToCopy = Rc<dyn Fn(&App) -> Option<String>>;

#[derive(Clone, Copy, PartialEq)]
pub enum CopyLook {
    OnHover,
    Beside(Text),
    InCommand,
    Plain,
}

#[derive(IntoElement, Clone)]
pub struct CopyButton {
    id: ElementId,
    name: Text,
    look: CopyLook,
    words: Words,
    text: TextToCopy,
    copies: Option<Copies>,
}

#[derive(Clone, Copy)]
pub enum Copies {
    CommandInStep(&'static str),
    CommandFor(Text),
}

impl Copies {
    fn told(self, words: &Words, cx: &App) -> SharedString {
        let told = match self {
            Self::CommandInStep(step) => {
                let told = words.copying(Text::CopyCommandInStep, cx);
                told.replace("{step}", step)
            }
            Self::CommandFor(host) => {
                let told = words.copying(Text::CopyCommandFor, cx);
                told.replace("{name}", words.get(host))
            }
        };
        told.into()
    }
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
            name,
            look,
            words: *words,
            text: Rc::new(text),
            copies: None,
        }
    }

    pub fn told_as(mut self, copies: Copies) -> Self {
        self.copies = Some(copies);
        self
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
        let said = |name, cx: &App| {
            let said = if copied { Text::Copied } else { name };
            SharedString::from(self.words.copying(said, cx))
        };
        let name = said(self.name, cx);
        let copies = self.copies.filter(|_| !copied);
        let told = copies.map_or_else(|| name.clone(), |copies| copies.told(&self.words, cx));
        let text = self.text;
        let button = Button::new(self.id)
            .track_focus(&focus)
            .flex_none()
            .when(self.look != CopyLook::Plain, |button| {
                button.icon(if copied {
                    IconName::Check
                } else {
                    IconName::Copy
                })
            })
            .accessibility_label(told)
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
                .label(said(label, cx)),
            CopyLook::InCommand | CopyLook::Plain => button.plain(cx).label(name),
        };
        div().flex_none().child(button)
    }
}

#[derive(IntoElement)]
pub struct Command {
    line: SharedString,
    copy: CopyButton,
}

impl Command {
    pub fn new(id: impl Into<ElementId>, line: impl Into<SharedString>, words: &Words) -> Self {
        let line = line.into();
        let copied = line.to_string();
        let text = move |_: &App| Some(copied.clone());
        Self {
            line,
            copy: CopyButton::new(id, Text::Copy, CopyLook::InCommand, words, text),
        }
    }

    pub fn told_as(mut self, copies: Copies) -> Self {
        self.copy = self.copy.told_as(copies);
        self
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
            .rounded(habits(cx).card_radius)
            .border_1()
            .border_color(cx.theme().border)
            .bg(theme::color(Token::Page, cx))
            .child(
                div()
                    .min_w_0()
                    .font_family(cx.theme().mono_font_family.clone())
                    .child(paragraph(&self.line)),
            )
            .child(self.copy)
    }
}

pub fn notices(state: &State, words: &Words, cx: &App) -> Vec<Div> {
    let trouble = state.settings_trouble.as_ref();
    let trouble = trouble.map(|trouble| settings_trouble(trouble, words, cx));
    let left = left_behind(state, words, cx);
    trouble.into_iter().chain(left).collect()
}

pub fn left_behind(state: &State, words: &Words, cx: &App) -> Vec<Div> {
    let on_host = state.left_on_host.as_ref();
    let on_host = on_host.map(|left| left_on_host(left, words, cx));
    let host_keys = (!state.host_keys_left.is_empty()).then(|| {
        let names: Vec<_> = state.host_keys_left.iter().map(String::as_str).collect();
        let text = words.about(Text::HostKeysStay, &listed(&names, state.language));
        let (id, dismiss) = ("dismiss-host-keys-left", Action::DismissHostKeysLeft);
        notice(&text, None, id, dismiss, words, cx)
    });
    on_host.into_iter().chain(host_keys).collect()
}

pub fn settings_trouble(trouble: &SettingsTrouble, words: &Words, cx: &App) -> Div {
    let text = match trouble {
        SettingsTrouble::Damaged { kept_as } => words.about(Text::SettingsDamaged, kept_as),
        SettingsTrouble::Unreadable => words.get(Text::SettingsUnreadable).to_owned(),
    };
    let (id, dismiss) = ("dismiss-settings-trouble", Action::DismissSettingsTrouble);
    notice(&text, None, id, dismiss, words, cx)
}

fn left_on_host(left: &LeftOnHost, words: &Words, cx: &App) -> Div {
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
                    .plain(cx)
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
        .h(habits(cx).title_bar_height)
        .pl(habits(cx).title_bar_start)
        .bg(transparent_black())
        .border_b_0()
        .child(content)
}

pub fn over_the_top(title_bar: TitleBar) -> Div {
    div().absolute().top_0().left_0().right_0().child(title_bar)
}

pub fn title_bar_button(
    id: impl Into<ElementId>,
    icon: impl Into<Icon>,
    label: impl Into<SharedString>,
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

pub fn stop_square(cx: &App) -> Div {
    div()
        .flex_none()
        .size(layout::STOP_SQUARE)
        .rounded(layout::TIGHT_GAP)
        .bg(cx.theme().foreground)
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
    tries_again(
        text_button(id, theme::color(Token::AccentText, cx), cx),
        host,
        words,
    )
}

pub fn tries_again(button: Button, host: &Host, words: &Words) -> Button {
    let id_to_try = host.id.clone();
    button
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
    Question::new(title, told, words.get(Text::Remove))
        .or(words.get(Text::Cancel))
        .destructive()
        .ask(window, cx, move |_, cx| {
            app::apply_later(remove.clone(), cx)
        });
}

pub fn sidebar(window: &mut Window, cx: &mut App) -> Div {
    let fill = sidebar_fill(window, cx);
    v_flex()
        .relative()
        .h_full()
        .pt(habits(cx).title_bar_height)
        .child(fill)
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

pub fn said_card(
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

pub fn card(cx: &App) -> Div {
    let card = div()
        .w_full()
        .p(layout::CARD_INSET)
        .rounded(habits(cx).card_radius)
        .bg(cx.theme().group_box);
    edged(card, cx)
}

pub fn explained(
    icon: impl Into<Icon>,
    color: Hsla,
    title: &str,
    told: &str,
    next: Option<Button>,
    cx: &App,
) -> Div {
    let icon = icon.into().flex_none().mt(layout::TIGHT_GAP);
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
                    .child(heading(title, layout::BODY_TEXT))
                    .child(note(told, cx))
                    .children(next),
            ),
    )
}

pub fn beside_info(said: impl IntoElement, cx: &App) -> Div {
    let icon = Icon::new(IconName::Info).small().flex_none();
    let icon = icon.mt(layout::TIGHT_GAP);
    h_flex()
        .items_start()
        .gap(layout::GAP)
        .child(icon.text_color(cx.theme().muted_foreground))
        .child(said)
}

pub fn bordered_card(cx: &App) -> Div {
    card(cx)
        .flex()
        .flex_col()
        .gap(layout::WIDE_GAP)
        .when(!theme::needs(cx).more_contrast, |card| {
            card.border_1().border_color(cx.theme().border)
        })
}

pub fn continue_button(id: &'static str, is_empty: bool, words: &Words, cx: &App) -> Button {
    Button::new(id)
        .main(cx)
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
