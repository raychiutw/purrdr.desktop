use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::input::Paste;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Div, Entity, FocusHandle, FontWeight, KeyDownEvent, MouseButton, Role, Window,
    div,
};
use purrdr_desktop_core::{
    Action, AnswerTrouble, CODE_LENGTH, Desktop, NewDevice, NewDeviceKey, NewDeviceOver,
    NewDeviceStep, State, Text, Token, Typed,
};

use crate::controls::ButtonLook as _;
use crate::dialogs::OpensDialogs as _;
use crate::keys::PasteText;
use crate::parts::{
    Words, bordered_card, device_name, labelled, paragraph, small_note, small_trouble,
};
use crate::system::habits;
use crate::system_panels::Question;
use crate::upkeep_parts::why;
use crate::{app, layout, theme};

pub const CONTEXT: &str = "NewDeviceCode";

pub struct NewDeviceView {
    desktop: Entity<Desktop>,
    asking: Option<(NewDeviceKey, DialogId)>,
    told: Option<Told>,
}

struct Told {
    device: NewDeviceKey,
    over: NewDeviceOver,
    dialog: Option<DialogId>,
}

struct Asking {
    desktop: Entity<Desktop>,
    device: NewDeviceKey,
    code: String,
    starts_over: bool,
    focus: FocusHandle,
}

impl NewDeviceView {
    pub fn new(desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_in(&desktop, window, |this, _, window, cx| {
            this.changed(window, cx);
        })
        .detach();
        cx.defer_in(window, Self::changed);
        Self {
            desktop,
            asking: None,
            told: None,
        }
    }

    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let device = state.new_device().cloned();
        let asks = device.as_ref().filter(|device| !device.is_over());
        let asks = asks.map(|device| device.key);
        if self.asking.is_some_and(|(shown, _)| Some(shown) != asks)
            && let Some((_, dialog)) = self.asking.take()
        {
            window.close_dialog_by_id(dialog, cx);
        }
        let over = device.and_then(|device| match device.step {
            NewDeviceStep::Over(over) => Some((device, over)),
            _ => None,
        });
        match (asks, over) {
            (Some(device), _) => {
                self.take_back(window, cx);
                if self.asking.is_none() {
                    self.ask(device, &words, window, cx);
                }
            }
            (None, Some((device, over))) => {
                let told = self.told.as_ref();
                if told.is_none_or(|told| (told.device, told.over) != (device.key, over)) {
                    self.take_back(window, cx);
                    self.told = Some(Told {
                        device: device.key,
                        over,
                        dialog: tell(&device, over, &words, window, cx),
                    });
                }
            }
            (None, None) => self.take_back(window, cx),
        }
    }

    fn take_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(dialog) = self.told.take().and_then(|told| told.dialog) {
            window.close_dialog_by_id(dialog, cx);
        }
    }

    fn ask(
        &mut self,
        device: NewDeviceKey,
        words: &Words,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let desktop = self.desktop.clone();
        let form = cx.new(|cx| Asking::new(desktop, device, window, cx));
        let focus = form.read(cx).focus.clone();
        let title = words.get(Text::NewDeviceWantsToJoin);
        let dialog = window.show_dialog(cx, move |dialog, _, _| {
            dialog
                .title(title)
                .width(layout::NARROW_DIALOG_WIDTH)
                .centered()
                .close_button(false)
                .overlay_closable(false)
                .on_ok(|_, _, _| false)
                .on_cancel(move |_, _, cx| {
                    app::apply_later(Action::PutNewDeviceAway(device), cx);
                    false
                })
                .child(form.clone())
        });
        window.focus(&focus, cx);
        self.asking = Some((device, dialog));
        app::apply_later(Action::NewDeviceAppears(device), cx);
    }
}

fn tell(
    device: &NewDevice,
    over: NewDeviceOver,
    words: &Words,
    window: &mut Window,
    cx: &mut App,
) -> Option<DialogId> {
    let (title, told) = match over {
        NewDeviceOver::TimedOut => (Text::NewDeviceTimedOut, Text::NobodyAnsweredNewDevice),
        NewDeviceOver::AllowedElsewhere => {
            (Text::NewDeviceHandledElsewhere, Text::SeeItInPairedDevices)
        }
        NewDeviceOver::NotAdded => (Text::NewDeviceNotAdded, Text::NewDeviceCanceledOrRefused),
        NewDeviceOver::TooManyWrongCodes => {
            (Text::NewDeviceNotAdded, Text::TooManyWrongDeviceCodes)
        }
        NewDeviceOver::NotSureAllowed => (Text::NotSureItWasAllowed, Text::SeeWhetherItConnected),
        NewDeviceOver::NotSureRefused => (Text::NotSureItWasRefused, Text::SeeWhetherItConnected),
        NewDeviceOver::Unknown => (Text::NewDeviceNoLongerWaits, Text::NewDeviceEndedWhileAway),
    };
    let told = words.about(told, device_name(&device.name, words));
    let question = Question::new(words.get(title), told, words.get(Text::Ok));
    let device = device.key;
    question.ask_either(window, cx, move |_, _, cx| {
        app::apply_later(Action::DismissNewDevice(device), cx);
    })
}

fn digits(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars().filter_map(|typed| {
        let full_width = u32::from(typed).checked_sub(u32::from('０'));
        let full_width = full_width.and_then(|digit| char::from_digit(digit, 10));
        full_width.or_else(|| typed.is_ascii_digit().then_some(typed))
    })
}

impl Asking {
    fn new(
        desktop: Entity<Desktop>,
        device: NewDeviceKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut was_wrong = false;
        cx.observe_in(&desktop, window, move |this, _, window, cx| {
            let step = this.device(cx).map(|device| device.step);
            let is_wrong = step == Some(NewDeviceStep::Asking(Some(AnswerTrouble::WrongCode)));
            if is_wrong && !std::mem::replace(&mut was_wrong, is_wrong) {
                this.starts_over = true;
                window.focus(&this.focus, cx);
            }
            was_wrong = is_wrong;
            cx.notify();
        })
        .detach();
        Self {
            desktop,
            device,
            code: String::new(),
            starts_over: false,
            focus: cx.focus_handle().tab_stop(true),
        }
    }

    fn device<'a>(&self, cx: &'a App) -> Option<&'a NewDevice> {
        let shown = self.desktop.read(cx).state().new_device();
        shown.filter(|device| device.key == self.device)
    }

    fn is_answering(&self, cx: &App) -> bool {
        let step = self.device(cx).map(|device| device.step);
        matches!(step, Some(NewDeviceStep::Answering { .. }))
    }

    fn write(&mut self, typed: &str, cx: &mut Context<Self>) {
        if self.is_answering(cx) {
            return;
        }
        let mut typed = digits(typed).peekable();
        if typed.peek().is_some() && std::mem::take(&mut self.starts_over) {
            self.code.clear();
        }
        let room = CODE_LENGTH - self.code.len();
        self.code.extend(typed.take(room));
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let pressed = &event.keystroke;
        let held = pressed.modifiers;
        if held.control || held.alt || held.platform || held.function {
            return;
        }
        if pressed.key == "backspace" {
            if !self.is_answering(cx) {
                self.starts_over = false;
                self.code.pop();
                cx.notify();
            }
        } else if pressed.key.chars().count() == 1 {
            self.write(pressed.key_char.as_deref().unwrap_or(&pressed.key), cx);
        } else {
            return;
        }
        cx.stop_propagation();
    }

    fn paste<A>(&mut self, _: &A, _: &mut Window, cx: &mut Context<Self>) {
        let pasted = cx.read_from_clipboard().and_then(|item| item.text());
        if let Some(pasted) = pasted {
            self.write(&pasted, cx);
        }
    }

    fn field(&self, is_wrong: bool, words: &Words, window: &Window, cx: &Context<Self>) -> Div {
        let has_focus = self.focus.is_focused(window);
        let edge = match is_wrong {
            true => cx.theme().danger,
            false => cx.theme().border,
        };
        let digits: Vec<_> = self.code.chars().collect();
        let cells = (0..CODE_LENGTH).map(|place| {
            let is_next = has_focus && !is_wrong && place == digits.len();
            h_flex()
                .justify_center()
                .w(layout::CODE_DIGIT.width)
                .h(layout::CODE_DIGIT.height)
                .rounded(habits(cx).card_radius)
                .bg(cx.theme().background)
                .border_1()
                .border_color(edge)
                .when(is_next, |cell| {
                    cell.border_2()
                        .border_color(theme::color(Token::AccentText, cx))
                })
                .when(place == CODE_LENGTH / 2, |cell| cell.ml(layout::GAP))
                .text_size(layout::CODE_TEXT)
                .font_weight(FontWeight::SEMIBOLD)
                .children(digits.get(place).map(ToString::to_string))
        });
        let focus = self.focus.clone();
        let field = div()
            .id("new-device-code")
            .test_support()
            .track_focus(&self.focus)
            .key_context(CONTEXT)
            .role(Role::TextInput)
            .aria_label(words.get(Text::CodeOnTheNewDevice))
            .aria_value(self.code.clone())
            .flex()
            .gap(layout::SEARCH_GAP)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_action(cx.listener(Self::paste::<PasteText>))
            .on_action(cx.listener(Self::paste::<Paste>))
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.focus(&focus, cx);
            })
            .children(cells);
        h_flex().w_full().justify_center().child(field)
    }

    fn buttons(&self, device: &NewDevice, words: &Words, cx: &Context<Self>) -> Div {
        let step = device.step;
        let is_answering = matches!(step, NewDeviceStep::Answering { .. });
        let allows = step == NewDeviceStep::Answering { allows: true };
        let may_answer = device.may_answer && !is_answering;
        let device = self.device;
        let allow = match allows {
            true => words.asking(Text::AllowingDevice, cx),
            false => words.get(Text::AllowDevice).to_owned(),
        };
        h_flex()
            .w_full()
            .justify_end()
            .gap(layout::GAP)
            .child(
                Button::new("refuse-new-device")
                    .plain(cx)
                    .label(words.get(Text::DontAllow))
                    .disabled(!may_answer)
                    .on_click(move |_, _, cx| {
                        app::apply_later(Action::RefuseNewDevice(device), cx);
                    }),
            )
            .child(
                div()
                    .capture_key_down(|event, _, cx| {
                        if event.keystroke.key == "enter" {
                            cx.stop_propagation();
                        }
                    })
                    .child(
                        Button::new("allow-new-device")
                            .plain(cx)
                            .label(allow)
                            .disabled(!may_answer || self.code.len() < CODE_LENGTH)
                            .on_click(cx.listener(|this, _, _, cx| {
                                let code = Typed::new(this.code.clone());
                                app::apply_later(Action::AllowNewDevice(this.device, code), cx);
                            })),
                    ),
            )
    }
}

fn centered() -> Div {
    v_flex().w_full().items_center().text_center()
}

fn card(device: &NewDevice, state: &State, words: &Words, cx: &App) -> Div {
    let mut hosts = state.hosts.iter();
    let host = hosts.find(|host| host.id == device.host);
    let host = host.map_or_else(String::new, |host| host.name.clone());
    let host = words.about(Text::NewDeviceHost, &host);
    let host = match device.is_read_only {
        true => format!("{host} · {}", words.get(Text::OnlyToLook)),
        false => host,
    };
    let name = device_name(&device.name, words).to_owned();
    let label = format!("{name}, {host}");
    bordered_card(cx).child(
        h_flex()
            .gap(layout::WIDE_GAP)
            .child(
                Icon::new(MoreIcons::MonitorSmartphone)
                    .size(layout::DEVICE_ICON)
                    .flex_none()
                    .text_color(theme::color(Token::AccentText, cx)),
            )
            .child(
                labelled("new-device", Role::Label, label.into())
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
                    .child(
                        div()
                            .text_size(layout::SMALL_TEXT)
                            .text_color(cx.theme().muted_foreground)
                            .child(host),
                    ),
            ),
    )
}

impl Render for Asking {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let page = v_flex()
            .w_full()
            .gap(layout::WIDE_GAP)
            .text_size(layout::BODY_TEXT);
        let Some(device) = self.device(cx) else {
            return page;
        };
        let trouble = match device.step {
            NewDeviceStep::Asking(trouble) => trouble,
            _ => None,
        };
        let is_wrong = trouble == Some(AnswerTrouble::WrongCode);
        let trouble = trouble.map(|trouble| match trouble {
            AnswerTrouble::WrongCode => words.get(Text::NewDeviceCodeIsWrong).to_owned(),
            AnswerTrouble::NotSure => words.get(Text::NotSureAnswerArrived).to_owned(),
            AnswerTrouble::NotSent(trouble) => {
                let not_sent = words.get(Text::NewDeviceAnswerNotSent);
                format!("{not_sent}\n{}", words.get(why(trouble)))
            }
        });
        let count = state.new_devices_in_line();
        let count = (count > 1).then(|| words.counted(Text::OneOfSeveralDevices, count));
        page.child(small_note(words.get(Text::OnlyYourOwnDevice), cx))
            .children(count.map(|count| small_note(&count, cx)))
            .child(card(device, state, &words, cx))
            .child(centered().child(paragraph(words.get(Text::TypeTheCodeItShows))))
            .child(self.field(is_wrong, &words, window, cx))
            .children(trouble.map(|trouble| small_trouble(&trouble, cx)))
            .child(centered().child(small_note(words.get(Text::NewDeviceEndsSoon), cx)))
            .child(self.buttons(device, &words, cx))
    }
}
