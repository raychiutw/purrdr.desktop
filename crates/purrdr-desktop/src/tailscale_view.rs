use gpui_kit::component::button::Button;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyWindowHandle, App, Context, Div, Entity, FocusHandle, FontWeight, Role, Window, div,
};
use purrdr_desktop_core::{
    Action, Desktop, HostId, TailscaleSignIn, TailscaleSignInKey, Text, Token,
};

use crate::controls::ButtonLook as _;
use crate::parts::{CopyButton, CopyLook, Words, bordered_card, labelled, note, small_note};
use crate::system::habits;
use crate::system_panels::Question;
use crate::{app, layout, theme};

pub struct TailscaleView {
    desktop: Entity<Desktop>,
    asking: Option<Shown<TailscaleSignInKey>>,
    told: Option<Shown<HostId>>,
}

struct Shown<T> {
    about: T,
    window: AnyWindowHandle,
    dialog: Option<DialogId>,
}

struct SigningIn {
    desktop: Entity<Desktop>,
    key: TailscaleSignInKey,
    focus: FocusHandle,
}

impl<T> Shown<T> {
    fn take_back(self, cx: &mut App) {
        let Some(dialog) = self.dialog else {
            return;
        };
        self.window
            .update(cx, |_, window, cx| window.close_dialog_by_id(dialog, cx))
            .ok();
    }
}

fn take_old<T: PartialEq>(
    shown: &mut Option<Shown<T>>,
    now: Option<&T>,
    windows: &[AnyWindowHandle],
) -> Option<Shown<T>> {
    shown.take_if(|shown| Some(&shown.about) != now || !windows.contains(&shown.window))
}

impl TailscaleView {
    pub fn new(desktop: Entity<Desktop>, cx: &mut Context<Self>) -> Self {
        cx.observe(&desktop, |_, _, cx| Self::follow_later(cx))
            .detach();
        Self {
            desktop,
            asking: None,
            told: None,
        }
    }

    pub fn follow_later(cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        cx.defer(move |cx| {
            this.update(cx, Self::follow).ok();
        });
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let asked = state.tailscale_sign_in.as_ref().map(|asked| asked.key);
        let unfinished = state.unfinished_sign_in.clone();
        let windows = cx.windows();
        if let Some(old) = take_old(&mut self.asking, asked.as_ref(), &windows) {
            old.take_back(cx);
        }
        if let Some(old) = take_old(&mut self.told, unfinished.as_ref(), &windows) {
            old.take_back(cx);
        }
        let Some(window) = app::window_to_ask_in(cx) else {
            return;
        };
        if let Some(key) = asked {
            if self.asking.is_none() {
                self.ask(key, window, cx);
            }
        } else if let Some(host) = unfinished
            && self.told.is_none()
        {
            let about = host.clone();
            let dialog = window.update(cx, |_, window, cx| tell(host, &words, window, cx));
            self.told = dialog.ok().map(|dialog| Shown {
                about,
                window,
                dialog,
            });
        }
    }

    fn ask(&mut self, key: TailscaleSignInKey, window: AnyWindowHandle, cx: &mut Context<Self>) {
        let desktop = self.desktop.clone();
        let dialog = window.update(cx, |_, window, cx| open(key, desktop, window, cx));
        self.asking = dialog.ok().map(|dialog| Shown {
            about: key,
            window,
            dialog: Some(dialog),
        });
    }
}

fn open(
    key: TailscaleSignInKey,
    desktop: Entity<Desktop>,
    window: &mut Window,
    cx: &mut App,
) -> DialogId {
    let form = cx.new(|cx| SigningIn::new(desktop.clone(), key, cx));
    let focus = form.read(cx).focus.clone();
    let dialog = window.open_dialog(cx, move |dialog, _, cx| {
        let state = desktop.read(cx).state();
        let asked = state.tailscale_sign_in.as_ref();
        let title = match asked.is_some_and(|asked| asked.is_opened) {
            true => Text::WaitingForTailscaleSignIn,
            false => Text::SignInToTailscale,
        };
        dialog
            .title(title.in_language(state.language))
            .width(layout::TEST_WIDTH)
            .centered()
            .close_button(false)
            .overlay_closable(false)
            .on_ok(|_, _, _| false)
            .on_cancel(move |_, _, cx| {
                app::apply_later(Action::CancelTailscaleSignIn(key), cx);
                false
            })
            .child(form.clone())
    });
    window.focus(&focus, cx);
    dialog
}

fn tell(host: HostId, words: &Words, window: &mut Window, cx: &mut App) -> Option<DialogId> {
    let question = Question::new(
        words.get(Text::TailscaleSignInNotFinished),
        words.get(Text::TailscaleSignInNotFinishedNext),
        words.get(Text::TryAgain),
    );
    let question = question.or(words.get(Text::Cancel));
    question.ask_either(window, cx, move |tries_again, _, cx| {
        let action = match tries_again {
            true => Action::TryHostAgain(host.clone()),
            false => Action::DismissUnfinishedSignIn,
        };
        app::apply_later(action, cx);
    })
}

impl SigningIn {
    fn new(desktop: Entity<Desktop>, key: TailscaleSignInKey, cx: &mut Context<Self>) -> Self {
        cx.observe(&desktop, |_, _, cx| cx.notify()).detach();
        Self {
            desktop,
            key,
            focus: cx.focus_handle(),
        }
    }

    fn asked<'a>(&self, cx: &'a App) -> Option<&'a TailscaleSignIn> {
        let asked = self.desktop.read(cx).state().tailscale_sign_in.as_ref();
        asked.filter(|asked| asked.key == self.key)
    }

    fn open_page(&self, cx: &mut Context<Self>) {
        let Some(page) = self.asked(cx).map(|asked| asked.page().to_owned()) else {
            return;
        };
        cx.open_url(&page);
        app::apply_later(Action::TailscaleSignInOpened(self.key), cx);
    }

    fn buttons(&self, is_opened: bool, words: &Words, cx: &Context<Self>) -> Div {
        let key = self.key;
        let desktop = self.desktop.clone();
        let page = move |cx: &App| {
            let asked = desktop.read(cx).state().tailscale_sign_in.as_ref()?;
            (asked.key == key).then(|| asked.page().to_owned())
        };
        let copy = CopyButton::new(
            "copy-sign-in-page",
            Text::CopyLink,
            CopyLook::InCommand,
            words,
            page,
        );
        let open = Button::new("open-sign-in-page");
        let open = match is_opened {
            true => open.plain(cx).label(words.get(Text::OpenPageAgain)),
            false => open.main(cx).label(words.get(Text::SignInInBrowser)),
        };
        h_flex()
            .w_full()
            .justify_end()
            .gap(layout::GAP)
            .child(
                Button::new("cancel-sign-in")
                    .plain(cx)
                    .label(words.get(Text::Cancel))
                    .on_click(move |_, _, cx| {
                        app::apply_later(Action::CancelTailscaleSignIn(key), cx);
                    }),
            )
            .children((!is_opened).then_some(copy))
            .child(open.on_click(cx.listener(|this, _, _, cx| this.open_page(cx))))
    }
}

fn who_asks(asked: &TailscaleSignIn, cx: &App) -> Div {
    let (name, address) = match &asked.host {
        Some(host) => (host, Some(&asked.destination)),
        None => (&asked.destination, None),
    };
    let label = match address {
        Some(address) => format!("{name}, {address}"),
        None => name.clone(),
    };
    bordered_card(cx).child(
        labelled("host-asking", Role::Label, label.into())
            .flex()
            .flex_col()
            .w_full()
            .min_w_0()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name.to_owned()),
            )
            .children(address.map(|address| small_note(address, cx))),
    )
}

fn page(asked: &TailscaleSignIn, words: &Words, cx: &App) -> impl IntoElement + use<> {
    let page = asked.page().to_owned();
    let label = format!("{}, {page}", words.get(Text::TailscaleSignInPage));
    labelled("sign-in-page", Role::Label, label.into())
        .w_full()
        .p(layout::WIDE_GAP)
        .rounded(habits(cx).card_radius)
        .border_1()
        .border_color(cx.theme().border)
        .bg(theme::color(Token::Page, cx))
        .font_family(cx.theme().mono_font_family.clone())
        .child(div().child(page))
}

impl Render for SigningIn {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let words = Words(self.desktop.read(cx).state().language);
        let shown = self.asked(cx).map(|asked| {
            let shown = v_flex().w_full().gap(layout::WIDE_GAP);
            let shown = if asked.is_opened {
                let told = words.get(Text::ContinuesAfterBrowserSignIn);
                shown
                    .child(note(told, cx))
                    .child(who_asks(asked, cx))
                    .child(
                        labelled("waits-for-sign-in", Role::Status, told.into()).child(
                            Spinner::new()
                                .small()
                                .color(theme::color(Token::AccentText, cx)),
                        ),
                    )
            } else {
                shown
                    .child(note(words.get(Text::TailscaleAsksToSignIn), cx))
                    .child(who_asks(asked, cx))
                    .child(small_note(words.get(Text::MayBeAJumpHost), cx))
                    .child(page(asked, &words, cx))
            };
            shown.child(self.buttons(asked.is_opened, &words, cx))
        });
        div()
            .id("tailscale-sign-in")
            .track_focus(&self.focus)
            .w_full()
            .pt(layout::TAG_GAP)
            .text_size(layout::BODY_TEXT)
            .children(shown)
    }
}
