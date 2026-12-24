use gpui_kit::component::button::Button;
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Entity, Window};
use purrdr_desktop_core::{
    Action, AppearanceChoice, Desktop, Language, LanguageChoice, State, Text, Token,
};

use crate::parts::{Words, card, heading, note, section, sidebar, sidebar_row, title_bar, warning};
use crate::{app, layout, licenses, theme};

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Category {
    General,
    Appearance,
    About,
}

impl Category {
    const ALL: [Self; 3] = [Self::General, Self::Appearance, Self::About];

    fn id(self) -> &'static str {
        match self {
            Self::General => "category-general",
            Self::Appearance => "category-appearance",
            Self::About => "category-about",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Self::General => IconName::Settings,
            Self::Appearance => IconName::Palette,
            Self::About => IconName::Info,
        }
    }

    fn name(self) -> Text {
        match self {
            Self::General => Text::General,
            Self::Appearance => Text::Appearance,
            Self::About => Text::About,
        }
    }
}

pub struct SettingsWindow {
    desktop: Entity<Desktop>,
    category: Category,
}

impl SettingsWindow {
    pub fn new(
        desktop: Entity<Desktop>,
        category: Category,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_in(&desktop, window, |this, _, window, cx| {
            this.show_title(window, cx);
            cx.notify();
        })
        .detach();
        let this = Self { desktop, category };
        this.show_title(window, cx);
        this
    }

    pub fn show(&mut self, category: Category, cx: &mut Context<Self>) {
        self.category = category;
        cx.notify();
    }

    fn show_title(&self, window: &mut Window, cx: &Context<Self>) {
        let language = self.desktop.read(cx).state().language;
        window.set_window_title(Text::Settings.in_language(language));
    }

    fn categories(&self, words: &Words, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        sidebar(cx)
            .w(layout::SETTINGS_SIDEBAR_WIDTH)
            .flex_none()
            .border_r_1()
            .border_color(cx.theme().sidebar_border)
            .px(layout::SIDEBAR_INSET)
            .gap(layout::TIGHT_GAP)
            .children(Category::ALL.map(|category| {
                let selected = category == self.category;
                let label = words.get(category.name());
                sidebar_row(category.id(), category.icon(), label, selected, cx)
                    .on_click(cx.listener(move |this, _, _, cx| this.show(category, cx)))
            }))
    }

    fn general(state: &State, words: &Words, cx: &Context<Self>) -> AnyElement {
        let choices = [
            LanguageChoice::System,
            LanguageChoice::Fixed(Language::English),
            LanguageChoice::Fixed(Language::TraditionalChinese),
        ];
        let group = RadioGroup::vertical("language")
            .selected_index(
                choices
                    .iter()
                    .position(|choice| *choice == state.language_choice),
            )
            .children(choices.map(|choice| match choice {
                LanguageChoice::System => {
                    Radio::new("language-system").label(words.get(Text::FollowSystem))
                }
                LanguageChoice::Fixed(language) => {
                    Radio::new(format!("language-{}", language.tag())).label(language.name())
                }
            }))
            .on_change(move |index, _, cx| {
                app::apply(Action::ChooseLanguage(choices[*index]), cx);
            });
        v_flex()
            .gap(layout::GAP)
            .child(section(words.get(Text::Language), cx))
            .child(card(cx).child(group))
            .into_any_element()
    }

    fn appearance(state: &State, words: &Words, cx: &Context<Self>) -> AnyElement {
        let choices = [
            (
                AppearanceChoice::System,
                "appearance-system",
                Text::FollowSystem,
            ),
            (AppearanceChoice::Light, "appearance-light", Text::Light),
            (AppearanceChoice::Dark, "appearance-dark", Text::Dark),
        ];
        let group = RadioGroup::vertical("appearance")
            .selected_index(
                choices
                    .iter()
                    .position(|(choice, ..)| *choice == state.appearance),
            )
            .children(choices.map(|(_, id, name)| Radio::new(id).label(words.get(name))))
            .on_change(move |index, _, cx| {
                app::apply(Action::ChooseAppearance(choices[*index].0), cx);
            });
        card(cx).child(group).into_any_element()
    }

    fn about(words: &Words, cx: &Context<Self>) -> AnyElement {
        card(cx)
            .child(heading("Purrdr"))
            .child(note(&format!("{} {VERSION}", words.get(Text::Version)), cx))
            .when_some(licenses::file(), |card, file| {
                card.child(
                    h_flex().child(
                        Button::new("third-party-licenses")
                            .small()
                            .outline()
                            .label(words.get(Text::ThirdPartyLicenses))
                            .on_click(move |_, _, cx| cx.open_with_system(&file)),
                    ),
                )
            })
            .into_any_element()
    }
}

impl Render for SettingsWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state().clone();
        let words = Words(state.language);
        let page = match self.category {
            Category::General => Self::general(&state, &words, cx),
            Category::Appearance => Self::appearance(&state, &words, cx),
            Category::About => Self::about(&words, cx),
        };
        h_flex()
            .relative()
            .size_full()
            .items_start()
            .bg(theme::color(Token::Page, cx))
            .child(self.categories(&words, cx))
            .child(
                v_flex()
                    .id("page")
                    .flex_1()
                    .h_full()
                    .overflow_y_scroll()
                    .pt(layout::TITLE_BAR_HEIGHT)
                    .px(layout::PAGE_INSET)
                    .pb(layout::PAGE_INSET)
                    .gap(layout::WIDE_GAP)
                    .child(heading(words.get(self.category.name())))
                    .child(page)
                    .when(!state.settings_saved, |page| {
                        page.child(warning(words.get(Text::SettingsNotSaved), cx))
                    }),
            )
            .child(title_bar(None))
    }
}
