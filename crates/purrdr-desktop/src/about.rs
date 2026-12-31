use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Div, Entity, Window, div, img};
use purrdr_desktop_core::{Desktop, Text, Token};

use crate::parts::{
    CopyButton, CopyLook, Words, card, heading, note, over_the_top, row, small_note, text_button,
    title_bar,
};
use crate::system::habits;
use crate::upkeep_parts::divider;
use crate::web_pages::{self, PRIVACY_POLICY};
use crate::{app, assets, layout, licenses, theme};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const COPYRIGHT: &str = "© 2026 Purrdr";

pub struct AboutWindow {
    desktop: Entity<Desktop>,
}

impl AboutWindow {
    pub fn new(desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_in(&desktop, window, |this, _, window, cx| {
            this.show_title(window, cx);
            cx.notify();
        })
        .detach();
        cx.observe_window_activation(window, |_, _, cx| {
            app::system_appearance_changed(cx);
            app::show_menus(cx);
            cx.notify();
        })
        .detach();
        let this = Self { desktop };
        this.show_title(window, cx);
        this
    }

    fn show_title(&self, window: &mut Window, cx: &Context<Self>) {
        let language = self.desktop.read(cx).state().language;
        window.set_window_title(Text::AboutPurrdr.in_language(language));
    }
}

impl Render for AboutWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app::show_what_can_be_copied(None, window, cx);
        let words = Words(self.desktop.read(cx).state().language);
        let accent = theme::color(Token::AccentText, cx);
        v_flex()
            .relative()
            .size_full()
            .items_center()
            .gap(layout::PAGE_INSET)
            .pt(habits(cx).title_bar_height)
            .text_size(layout::BODY_TEXT)
            .bg(cx.theme().background)
            .child(over_the_top(title_bar(div(), cx).window_controls(false)))
            .child(who(&words, cx))
            .child(
                v_flex()
                    .items_center()
                    .children(licenses::file().map(|file| {
                        text_button("third-party-licenses", accent, cx)
                            .label(words.asking(Text::ThirdPartyLicensesEllipsis, cx))
                            .on_click(move |_, _, cx| cx.open_with_system(&file))
                    }))
                    .child(
                        text_button("privacy-policy", accent, cx)
                            .label(words.asking(Text::PrivacyPolicyEllipsis, cx))
                            .on_click(|_, _, cx| web_pages::open(PRIVACY_POLICY, cx)),
                    ),
            )
            .child(small_note(COPYRIGHT, cx))
    }
}

fn who(words: &Words, cx: &App) -> Div {
    let version = format!("{} {VERSION}", words.get(Text::Version));
    let copy = CopyButton::new(
        "copy-version",
        Text::CopyVersion,
        CopyLook::OnHover,
        words,
        |_| Some(VERSION.to_owned()),
    );
    v_flex()
        .items_center()
        .gap(layout::GAP)
        .child(img(assets::ICON).size(layout::ABOUT_ICON).flex_none())
        .child(heading("Purrdr", layout::TITLE_TEXT))
        .child(
            h_flex()
                .relative()
                .group("message")
                .px(layout::ABOUT_COPY_SPACE)
                .child(note(&version, cx))
                .child(div().absolute().right_0().child(copy)),
        )
}

pub fn page(words: &Words, cx: &App) -> AnyElement {
    let privacy = words.get(Text::PrivacyPolicy);
    let opens = words.get(Text::OpensInBrowser);
    v_flex()
        .gap(layout::PAGE_INSET)
        .child(who(words, cx))
        .child(
            card(cx)
                .p_0()
                .children(licenses::file().map(|file| {
                    let name = words.get(Text::ThirdPartyLicenses);
                    let icon = Icon::new(IconName::ChevronRight).small();
                    line("third-party-licenses", name, name.into(), icon, cx)
                        .on_click(move |_, _, cx| cx.open_with_system(&file))
                }))
                .children(licenses::file().map(|_| divider(cx)))
                .child({
                    let shown = h_flex()
                        .gap(layout::GAP)
                        .child(opens)
                        .child(Icon::new(IconName::ExternalLink).small());
                    let label = format!("{privacy}, {opens}");
                    line("privacy-policy", privacy, label, shown, cx)
                        .on_click(|_, _, cx| web_pages::open(PRIVACY_POLICY, cx))
                }),
        )
        .into_any_element()
}

fn line(
    id: &'static str,
    name: &'static str,
    label: String,
    shown: impl IntoElement + Styled,
    cx: &App,
) -> Button {
    Button::new(id)
        .ghost()
        .w_full()
        .h_auto()
        .p(layout::CARD_INSET)
        .rounded(habits(cx).card_radius)
        .accessibility_label(label)
        .child(row(
            name,
            shown
                .text_color(cx.theme().muted_foreground)
                .into_any_element(),
        ))
}
