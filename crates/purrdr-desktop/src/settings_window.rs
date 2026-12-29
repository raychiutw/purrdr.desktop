use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::{RadioGroup, TestSupportExt as _};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::radio::Radio;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Anchor, AnyElement, Axis, Context, Div, Entity, Window, div, relative};
use purrdr_desktop_core::{
    Action, AppearanceChoice, Desktop, Language, LanguageChoice, PaletteMode, SettingsPage, State,
    Text, Token,
};

use crate::hosts_page::HostsPage;
use crate::parts::{
    Words, card, heading, note, over_the_top, paw, row, settings_trouble, sidebar, sidebar_row,
    title_bar, title_bar_button, warning,
};
use crate::system::habits;
use crate::{app, layout, licenses, notifications_page, theme};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn categories() -> [(SettingsPage, &'static str, Icon); 5] {
    [
        (
            SettingsPage::General,
            "category-general",
            IconName::Settings.into(),
        ),
        (
            SettingsPage::Appearance,
            "category-appearance",
            MoreIcons::Contrast.into(),
        ),
        (
            SettingsPage::Hosts,
            "category-hosts",
            MoreIcons::Monitor.into(),
        ),
        (
            SettingsPage::Notifications,
            "category-notifications",
            IconName::Bell.into(),
        ),
        (SettingsPage::About, "category-about", IconName::Info.into()),
    ]
}

fn name(page: SettingsPage) -> Text {
    match page {
        SettingsPage::General => Text::General,
        SettingsPage::Appearance => Text::Appearance,
        SettingsPage::Hosts => Text::Hosts,
        SettingsPage::Notifications => Text::Notifications,
        SettingsPage::About => Text::About,
    }
}

pub struct SettingsWindow {
    desktop: Entity<Desktop>,
    hosts: Entity<HostsPage>,
}

impl SettingsWindow {
    pub fn new(desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_in(&desktop, window, |this, _, window, cx| {
            this.show_title(window, cx);
            cx.notify();
        })
        .detach();
        app::look_up_system_choices(cx);
        cx.observe_window_activation(window, |_, window, cx| {
            if window.is_window_active() {
                app::look_up_system_choices(cx);
            }
            app::show_menus(cx);
            cx.notify();
        })
        .detach();
        let this = Self {
            hosts: cx.new(|cx| HostsPage::new(desktop.clone(), cx)),
            desktop,
        };
        this.show_title(window, cx);
        this
    }

    fn show_title(&self, window: &mut Window, cx: &Context<Self>) {
        let state = self.desktop.read(cx).state();
        window.set_window_title(name(state.settings_page).in_language(state.language));
    }

    fn categories(
        state: &State,
        words: &Words,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        sidebar(cx)
            .w(layout::SETTINGS_SIDEBAR_WIDTH)
            .flex_none()
            .border_r_1()
            .border_color(cx.theme().sidebar_border)
            .px(layout::SIDEBAR_INSET)
            .gap(layout::TIGHT_GAP)
            .children(categories().map(|(page, id, icon)| {
                sidebar_row(
                    id,
                    icon,
                    words.get(name(page)),
                    page == state.settings_page,
                    window.is_window_active(),
                    cx,
                )
                .on_click(move |_, _, cx| app::apply(Action::ShowSettingsPage(page), cx))
            }))
    }

    fn general(state: &State, words: &Words, cx: &Context<Self>) -> AnyElement {
        let follow_system = words.get(Text::FollowSystem);
        let current = state.language_choice;
        let shown = match (current, state.language) {
            (LanguageChoice::System, Language::English) => {
                format!("{follow_system} ({})", state.language.name())
            }
            (LanguageChoice::System, Language::TraditionalChinese) => {
                format!("{follow_system}（{}）", state.language.name())
            }
            (LanguageChoice::Fixed(language), _) => language.name().to_owned(),
        };
        let choices = [
            (LanguageChoice::System, follow_system),
            (
                LanguageChoice::Fixed(Language::English),
                Language::English.name(),
            ),
            (
                LanguageChoice::Fixed(Language::TraditionalChinese),
                Language::TraditionalChinese.name(),
            ),
        ];
        let name = words.get(Text::Language);
        let menu = Button::new("language")
            .outline()
            .small()
            .h(layout::CONTROL_SIZE)
            .accessibility_label(format!("{name}: {shown}"))
            .label(shown)
            .dropdown_caret(true)
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                choices.into_iter().fold(
                    menu.min_w(layout::LANGUAGE_MENU_WIDTH),
                    |menu, (choice, name)| {
                        menu.item(
                            PopupMenuItem::new(name)
                                .checked(choice == current)
                                .on_click(move |_, _, cx| {
                                    app::apply(Action::ChooseLanguage(choice), cx);
                                }),
                        )
                    },
                )
            });
        let check = notifications_page::switch(
            "check-every-day",
            Text::CheckEveryDay,
            state.checks_every_day,
            Action::CheckEveryDay,
            words,
        );
        let check = notifications_page::choice(
            Text::CheckEveryDay,
            Text::HowCheckingWorks,
            check,
            words,
            cx,
        );
        v_flex()
            .gap(layout::WIDE_GAP)
            .child(card(cx).child(row(name, menu.into_any_element())))
            .child(card(cx).p_0().child(check))
            .into_any_element()
    }

    fn appearance(state: &State, words: &Words, cx: &Context<Self>) -> AnyElement {
        let choices = [
            (
                AppearanceChoice::System,
                "appearance-system",
                "appearance-system-preview",
                Text::FollowSystem,
            ),
            (
                AppearanceChoice::Light,
                "appearance-light",
                "appearance-light-preview",
                Text::Light,
            ),
            (
                AppearanceChoice::Dark,
                "appearance-dark",
                "appearance-dark-preview",
                Text::Dark,
            ),
        ];
        card(cx)
            .child(
                RadioGroup::new("appearance")
                    .axis(Axis::Horizontal)
                    .flex()
                    .gap(layout::CARD_INSET)
                    .children(choices.map(|(choice, id, preview_id, label)| {
                        let selected = choice == state.appearance;
                        let choose = move |cx: &mut gpui_kit::App| {
                            app::apply(Action::ChooseAppearance(choice), cx);
                        };
                        v_flex()
                            .flex_1()
                            .items_center()
                            .gap(layout::WIDE_GAP)
                            .child(
                                preview(choice)
                                    .rounded(layout::CONTROL_RADIUS)
                                    .border_2()
                                    .border_color(if selected {
                                        theme::color(Token::Accent, cx)
                                    } else {
                                        cx.theme().border
                                    })
                                    .id(preview_id)
                                    .test_support()
                                    .on_click(move |_, _, cx| choose(cx)),
                            )
                            .child(
                                Radio::new(id)
                                    .small()
                                    .label(words.get(label))
                                    .checked(selected)
                                    .on_change(move |_, _, cx| choose(cx)),
                            )
                    })),
            )
            .into_any_element()
    }

    fn about(words: &Words, cx: &Context<Self>) -> AnyElement {
        v_flex()
            .gap(layout::PAGE_INSET)
            .child(
                v_flex()
                    .items_center()
                    .gap(layout::GAP)
                    .child(paw(layout::ABOUT_PAW))
                    .child(heading("Purrdr", layout::TITLE_TEXT))
                    .child(note(&format!("{} {VERSION}", words.get(Text::Version)), cx)),
            )
            .when_some(licenses::file(), |page, file| {
                let name = words.get(Text::ThirdPartyLicenses);
                page.child(
                    card(cx).p_0().child(
                        Button::new("third-party-licenses")
                            .ghost()
                            .w_full()
                            .h_auto()
                            .p(layout::CARD_INSET)
                            .rounded(layout::CARD_RADIUS)
                            .accessibility_label(name)
                            .child(row(
                                name,
                                Icon::new(IconName::ChevronRight)
                                    .small()
                                    .text_color(cx.theme().muted_foreground)
                                    .into_any_element(),
                            ))
                            .on_click(move |_, _, cx| cx.open_with_system(&file)),
                    ),
                )
            })
            .into_any_element()
    }
}

impl Render for SettingsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app::show_what_can_be_copied(None, window, cx);
        let state = self.desktop.read(cx).state().clone();
        let words = Words(state.language);
        let page = match state.settings_page {
            SettingsPage::General => Self::general(&state, &words, cx),
            SettingsPage::Appearance => Self::appearance(&state, &words, cx),
            SettingsPage::Hosts => self.hosts.clone().into_any_element(),
            SettingsPage::Notifications => {
                notifications_page::page(&state, &words, cx).into_any_element()
            }
            SettingsPage::About => Self::about(&words, cx),
        };
        let draws_close = habits(cx).draws_close(window.window_decorations());
        let close = h_flex()
            .flex_1()
            .justify_end()
            .pr(layout::TITLE_BAR_END)
            .when(draws_close, |bar| {
                bar.child(
                    title_bar_button(
                        "close-settings",
                        IconName::WindowClose,
                        words.get(Text::CloseWindow),
                        cx,
                    )
                    .on_click(|_, window, _| window.remove_window()),
                )
            });
        h_flex()
            .relative()
            .size_full()
            .items_start()
            .text_size(layout::BODY_TEXT)
            .bg(theme::color(Token::Page, cx))
            .child(Self::categories(&state, &words, window, cx))
            .child(
                v_flex()
                    .id("page")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .px(layout::PAGE_INSET)
                    .pb(layout::PAGE_INSET)
                    .child(
                        h_flex()
                            .flex_none()
                            .h(layout::TITLE_BAR_HEIGHT)
                            .child(heading(
                                words.get(name(state.settings_page)),
                                layout::BODY_TEXT,
                            )),
                    )
                    .child(page)
                    .children(state.settings_trouble.as_ref().map(|trouble| {
                        div()
                            .pt(layout::WIDE_GAP)
                            .child(settings_trouble(trouble, &words, cx))
                    }))
                    .when(!state.settings_saved, |page| {
                        page.child(
                            div()
                                .pt(layout::WIDE_GAP)
                                .child(warning(words.get(Text::SettingsNotSaved), cx)),
                        )
                    }),
            )
            .child(over_the_top(title_bar(close, cx).window_controls(false)))
    }
}

fn preview(choice: AppearanceChoice) -> Div {
    let modes: &[PaletteMode] = match choice {
        AppearanceChoice::System => &[PaletteMode::Light, PaletteMode::Dark],
        AppearanceChoice::Light => &[PaletteMode::Light],
        AppearanceChoice::Dark => &[PaletteMode::Dark],
    };
    let (first, last) = (modes[0], modes[modes.len() - 1]);
    div()
        .relative()
        .flex()
        .w_full()
        .h(layout::PREVIEW_HEIGHT)
        .overflow_hidden()
        .child(
            div()
                .flex_none()
                .w(layout::PREVIEW_SIDEBAR)
                .h_full()
                .bg(theme::color_in(first, Token::SurfaceList)),
        )
        .children(modes.iter().map(|mode| {
            div()
                .flex_1()
                .h_full()
                .bg(theme::color_in(*mode, Token::SurfaceChat))
        }))
        .child(
            v_flex()
                .absolute()
                .right_0()
                .bottom_0()
                .w(relative(0.69))
                .p(layout::GAP)
                .gap(layout::PREVIEW_LINE_HEIGHT)
                .child(
                    div()
                        .self_end()
                        .w(relative(0.4))
                        .h(layout::PREVIEW_BAR_HEIGHT)
                        .rounded_full()
                        .bg(theme::color_in(last, Token::Accent)),
                )
                .child(
                    div()
                        .w(relative(0.7))
                        .h(layout::PREVIEW_LINE_HEIGHT)
                        .rounded_full()
                        .bg(theme::color_in(last, Token::StatusIdle)),
                ),
        )
}
