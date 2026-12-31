use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::{RadioGroup, TestSupportExt as _};
use gpui_kit::component::button::Button;
use gpui_kit::component::radio::Radio;
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Axis, Context, Div, Entity, FontWeight, Role, Window, div, relative,
};
use purrdr_desktop_core::{
    Action, AppearanceChoice, Desktop, Host, HostPart, Language, LanguageChoice, PaletteMode,
    RelayAct, RelayPage, Reloading, SettingsPage, ShellQuestion, State, Text, Token,
};

use crate::controls::tool_group;
use crate::herdr_page::HERDR;
use crate::host_page::{self, HostPage};
use crate::menu::{Choice, Menu, pop_up_button};
use crate::parts::{
    Words, card, choice, heading, labelled, over_the_top, reloading, row, settings_trouble,
    sidebar, sidebar_row, switch, title_bar, title_bar_button, warning,
};
use crate::relay_page::{self, RelayView};
use crate::system::habits;
use crate::{
    about, app, hosts_page, layout, notifications_page, offline_page, shell_window, system_panels,
    terminal_choices, theme, tools_page, usage_page,
};

fn categories(cx: &App) -> Vec<(SettingsPage, &'static str, Icon)> {
    let mut categories = vec![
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
            SettingsPage::Notifications,
            "category-notifications",
            IconName::Bell.into(),
        ),
        (
            SettingsPage::Hosts,
            "category-hosts",
            MoreIcons::Monitor.into(),
        ),
        (
            SettingsPage::Usage,
            "category-usage",
            MoreIcons::Gauge.into(),
        ),
    ];
    if !habits(cx).about_window {
        categories.push((SettingsPage::About, "category-about", IconName::Info.into()));
    }
    categories
}

fn shown_page(state: &State, cx: &App) -> SettingsPage {
    match state.settings_page {
        SettingsPage::About if habits(cx).about_window => SettingsPage::General,
        page => page,
    }
}

fn name(page: SettingsPage) -> Text {
    match page {
        SettingsPage::General => Text::General,
        SettingsPage::Appearance => Text::Appearance,
        SettingsPage::Hosts => Text::Hosts,
        SettingsPage::Notifications => Text::Notifications,
        SettingsPage::Usage => Text::Usage,
        SettingsPage::About => Text::About,
    }
}

pub fn may_close(window: &mut Window, cx: &mut App) -> bool {
    let state = app::desktop(cx).read(cx).state();
    let (page, words) = (state.relay_page.clone(), Words(state.language));
    if app::is_quitting(cx) || !relay_page::drops_code(page.as_ref()) {
        return true;
    }
    window.activate_window();
    if !window.has_active_dialog(cx) {
        let settings = window.window_handle();
        relay_page::leaving(page.as_ref(), &words, window, cx, move |cx| {
            cx.defer(move |cx| {
                settings
                    .update(cx, |_, window, _| window.remove_window())
                    .ok();
            });
        });
    }
    false
}

pub struct SettingsWindow {
    desktop: Entity<Desktop>,
    host: Entity<HostPage>,
    shell_question: Option<ShellQuestion>,
    relay: Entity<RelayView>,
    sees_usage: bool,
}

impl SettingsWindow {
    pub fn new(desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_in(&desktop, window, |this, _, window, cx| {
            this.see_usage(cx);
            this.show_title(window, cx);
            this.ask_about_shell(window, cx);
            cx.notify();
        })
        .detach();
        app::look_up_system_choices(cx);
        system_panels::leave_out_of_window_menu(window);
        window.on_window_should_close(cx, may_close);
        cx.observe_window_activation(window, |this, window, cx| {
            let is_active = window.is_window_active();
            app::apply_later(Action::LookAtSettings(is_active), cx);
            if is_active {
                if this.sees_usage {
                    app::apply_later(Action::SeeUsage(true), cx);
                }
                app::look_up_system_choices(cx);
            }
            app::system_appearance_changed(cx);
            app::show_menus(cx);
            cx.notify();
        })
        .detach();
        cx.on_release(|this, cx| {
            app::apply_later(Action::LookAtSettings(false), cx);
            app::apply_later(Action::OnRelay(RelayAct::Leave), cx);
            if this.sees_usage {
                app::apply_later(Action::SeeUsage(false), cx);
            }
        })
        .detach();
        let mut this = Self {
            host: cx.new(|cx| HostPage::new(desktop.clone(), cx)),
            relay: cx.new(|cx| RelayView::new(desktop.clone(), window, cx)),
            desktop,
            shell_question: None,
            sees_usage: false,
        };
        this.see_usage(cx);
        this.show_title(window, cx);
        this
    }

    fn ask_about_shell(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let host = state.host_page.clone();
        let question = state.shell_question.clone();
        let question = question.filter(|question| {
            matches!(question, ShellQuestion::End { window: None, .. }) && host.is_some()
        });
        if std::mem::replace(&mut self.shell_question, question.clone()) != question
            && let Some((question, host)) = question.zip(host)
        {
            shell_window::ask(question, &host, &words, window, cx);
        }
    }

    fn see_usage(&mut self, cx: &mut Context<Self>) {
        let page = self.desktop.read(cx).state().settings_page;
        let sees = page == SettingsPage::Usage;
        if std::mem::replace(&mut self.sees_usage, sees) != sees {
            app::apply_later(Action::SeeUsage(sees), cx);
        }
    }

    fn show_title(&self, window: &mut Window, cx: &Context<Self>) {
        let state = self.desktop.read(cx).state();
        window.set_window_title(name(shown_page(state, cx)).in_language(state.language));
    }

    fn categories(
        state: &State,
        words: &Words,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        sidebar(window, cx)
            .w(layout::SETTINGS_SIDEBAR_WIDTH)
            .flex_none()
            .border_r_1()
            .border_color(cx.theme().sidebar_border)
            .px(layout::SIDEBAR_INSET)
            .gap(layout::TIGHT_GAP)
            .children(categories(cx).into_iter().map(|(page, id, icon)| {
                sidebar_row(
                    id,
                    icon,
                    words.get(name(page)),
                    page == shown_page(state, cx),
                    window.is_window_active(),
                    cx,
                )
                .on_click(move |_, window, cx| {
                    let state = app::desktop(cx).read(cx).state();
                    let (shown, words) = (state.relay_page.clone(), Words(state.language));
                    relay_page::leaving(shown.as_ref(), &words, window, cx, move |cx| {
                        app::apply(Action::ShowSettingsPage(page), cx);
                    });
                })
            }))
    }

    fn title(state: &State, words: &Words, cx: &Context<Self>) -> Div {
        let host = host_page::shown(state).filter(|_| state.settings_page == SettingsPage::Hosts);
        let title = h_flex()
            .absolute()
            .top_0()
            .left(layout::SETTINGS_SIDEBAR_WIDTH)
            .right(layout::CONTROL_SIZE + layout::TITLE_BAR_END)
            .h(habits(cx).title_bar_height);
        if let Some(page) = relay_page::shown(state) {
            return title
                .pl(layout::CARD_INSET)
                .gap(layout::GAP)
                .child(back_from_relay(page, words, cx))
                .child(page_name(relay_page::title(page, state, words)));
        }
        let part = host_page::part(state);
        let shown = match &part {
            Some(HostPart::HostService) => words.get(Text::HostService).to_owned(),
            Some(HostPart::Herdr) => HERDR.to_owned(),
            Some(HostPart::Tool(id)) => {
                let upkeep = state.host_upkeep.as_ref();
                upkeep
                    .map(|upkeep| tools_page::name(upkeep, id))
                    .unwrap_or_default()
            }
            Some(HostPart::Agents) => words.get(Text::AgentIntegration).to_owned(),
            Some(HostPart::Devices) => words.get(Text::PairedDevices).to_owned(),
            Some(HostPart::Files) => words.get(Text::FileManagement).to_owned(),
            Some(HostPart::Shells) => words.get(Text::LoginShell).to_owned(),
            None => host.map(|host| host.name.clone()).unwrap_or_default(),
        };
        match host {
            Some(host) => title
                .pl(layout::CARD_INSET)
                .gap(layout::GAP)
                .child(back(host, part, words, cx))
                .child(page_name(shown))
                .when(host.reloading == Some(Reloading::TakesLong), |title| {
                    title.child(reloading(words, cx))
                }),
            None => {
                let is_reloading = state.settings_page == SettingsPage::Hosts;
                title
                    .pl(layout::PAGE_INSET)
                    .gap(layout::WIDE_GAP)
                    .child(heading(
                        words.get(name(shown_page(state, cx))),
                        layout::BASE_TEXT,
                    ))
                    .when(is_reloading && state.is_reloading(), |title| {
                        title.child(reloading(words, cx))
                    })
            }
        }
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
        let label = format!("{name}: {shown}");
        let menu = move |_: &mut Window, _: &mut App| {
            let menu = Menu::new().min_w(layout::LANGUAGE_MENU_WIDTH);
            choices.into_iter().fold(menu, |menu, (choice, name)| {
                let choose = move |_: &mut Window, cx: &mut App| {
                    app::apply(Action::ChooseLanguage(choice), cx);
                };
                let is_current = choice == current;
                menu.choice(Choice::new(name).checked(is_current).on_choose(choose))
            })
        };
        let button = pop_up_button("language", label, shown, false, menu, cx);
        let check = switch(
            "check-every-day",
            Text::CheckEveryDay,
            state.checks_every_day,
            Action::CheckEveryDay,
            words,
        );
        let check = choice(
            Text::CheckEveryDay,
            Text::HowCheckingWorks,
            check.small(),
            words,
            cx,
        );
        v_flex()
            .gap(layout::WIDE_GAP)
            .child(card(cx).child(row(name, button)))
            .child(card(cx).p_0().child(check))
            .child(offline_page::section(state, words, cx))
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
        let shown = card(cx).child(
            RadioGroup::new("appearance")
                .axis(Axis::Horizontal)
                .flex()
                .gap(layout::CARD_INSET)
                .children(choices.map(|(choice, id, preview_id, label)| {
                    let selected = choice == state.appearance;
                    let choose = move |cx: &mut App| {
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
        );
        v_flex()
            .w_full()
            .child(shown)
            .child(terminal_choices::section(state, words, cx))
            .into_any_element()
    }
}

impl Render for SettingsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app::show_what_can_be_copied(None, window, cx);
        let state = self.desktop.read(cx).state().clone();
        let words = Words(state.language);
        let page = match shown_page(&state, cx) {
            SettingsPage::General => Self::general(&state, &words, cx),
            SettingsPage::Appearance => Self::appearance(&state, &words, cx),
            SettingsPage::Hosts if host_page::shown(&state).is_some() => {
                self.host.clone().into_any_element()
            }
            SettingsPage::Hosts if relay_page::shown(&state).is_some() => {
                self.relay.clone().into_any_element()
            }
            SettingsPage::Hosts => hosts_page::page(&state, &words, cx).into_any_element(),
            SettingsPage::Notifications => {
                notifications_page::page(&state, &words, cx).into_any_element()
            }
            SettingsPage::Usage => usage_page::page(&state, &words, cx).into_any_element(),
            SettingsPage::About => about::page(&words, cx),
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
                    .on_click(|_, window, cx| {
                        if may_close(window, cx) {
                            window.remove_window();
                        }
                    }),
                )
            });
        h_flex()
            .relative()
            .size_full()
            .items_start()
            .text_size(layout::BODY_TEXT)
            .bg(if habits(cx).mac_look {
                cx.theme().background
            } else {
                theme::color(Token::Page, cx)
            })
            .child(Self::categories(&state, &words, window, cx))
            .child(over_the_top(title_bar(close, cx).window_controls(false)))
            .child(Self::title(&state, &words, cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .pt(habits(cx).title_bar_height)
                    .child(
                        v_flex()
                            .id("page")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .px(layout::PAGE_INSET)
                            .pb(layout::PAGE_INSET)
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
                    ),
            )
    }
}

fn back(host: &Host, part: Option<HostPart>, words: &Words, cx: &App) -> impl IntoElement + use<> {
    let (label, action) = match part {
        Some(_) => (
            words.about(Text::BackTo, &host.name),
            Action::ShowHostPage(host.id.clone()),
        ),
        None => (
            words.get(Text::BackToHosts).to_owned(),
            Action::LeaveHostPage,
        ),
    };
    let button = back_button("leave-host", label, cx)
        .on_click(move |_, _, cx| app::apply_later(action.clone(), cx));
    tool_group([button], cx).occlude()
}

fn back_from_relay(page: &RelayPage, words: &Words, cx: &App) -> impl IntoElement + use<> {
    let (page, words) = (page.clone(), *words);
    let label = words.get(relay_page::back(&page)).to_owned();
    let button = back_button("leave-relay", label, cx).on_click(move |_, window, cx| {
        relay_page::leaving(Some(&page), &words, window, cx, |cx| {
            app::apply_later(Action::OnRelay(RelayAct::GoBack), cx);
        });
    });
    tool_group([button], cx).occlude()
}

fn back_button(id: &'static str, label: String, cx: &App) -> Button {
    let icon = if habits(cx).mac_look {
        IconName::ChevronLeft
    } else {
        IconName::ArrowLeft
    };
    title_bar_button(id, icon, "", cx)
        .accessibility_label(label.clone())
        .tooltip(label)
}

fn page_name(name: String) -> impl IntoElement {
    labelled("host-name", Role::Heading, name.clone().into())
        .min_w_0()
        .truncate()
        .text_size(layout::BASE_TEXT)
        .font_weight(FontWeight::SEMIBOLD)
        .child(name)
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
