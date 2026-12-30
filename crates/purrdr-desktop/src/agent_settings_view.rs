use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, FontWeight, Role, div};
use purrdr_desktop_core::{
    Action, AgentSetting, AgentSettings, Chat, ChatKey, Model, NotSwitched, PermissionMode,
    SettingsLock, State, Text, Token, Ultracode, UltracodeLock, Viewer, Wanted, WhyNotSwitched,
};

use crate::controls::ButtonLook as _;
use crate::menu::{Choice, Menu, opens_menu_above};
use crate::new_chat_view::{effort_name, mode_told};
use crate::parts::{Command, UPDATE, Words, heading, labelled, small_note};
use crate::{app, layout, theme};

const ULTRACODE: &str = "Ultracode";

struct Pill {
    id: &'static str,
    name: Text,
    prefix: Option<Text>,
    shown: String,
    switching: Option<String>,
    is_disabled: bool,
}

pub fn agent_settings_bar(
    state: &State,
    viewer: &Viewer,
    is_narrow: bool,
    words: &Words,
    cx: &App,
) -> Vec<AnyElement> {
    let chat = state.chat_in(viewer).map(|chat| chat.key.clone());
    let Some((chat, view)) = chat.zip(state.view(viewer)) else {
        return Vec::new();
    };
    let settings = &view.agent_settings;
    let pill = |id, name, prefix: Option<Text>, shown: String, switching| Pill {
        id,
        name,
        prefix: prefix.filter(|_| !is_narrow),
        shown,
        switching,
        is_disabled: !settings.can_switch(),
    };
    let to = |name: &str| words.about(Text::SwitchingTo, name);
    let model = settings.model.as_ref().map(|model| {
        let switching = match &settings.switching {
            Some(Wanted::Model(model)) => Some(to(&model.name)),
            _ => None,
        };
        let shown = model.now.as_ref().map(|model| model.name.clone());
        let shown = shown.unwrap_or_else(|| words.get(Text::Model).to_owned());
        let pill = pill("model", Text::Model, None, shown, switching);
        let choices = choices(&chat, model, words, |model| {
            (model.name.clone(), None, Wanted::Model(model.clone()))
        });
        pill.element(choices, words, cx)
    });
    let effort = settings.effort.as_ref().map(|effort| {
        let switching = match &settings.switching {
            Some(Wanted::Effort(effort)) => Some(to(&effort_name(effort, effort, words))),
            Some(Wanted::Ultracode(true)) => Some(words.get(Text::TurningOnUltracode).to_owned()),
            Some(Wanted::Ultracode(false)) => Some(words.get(Text::TurningOffUltracode).to_owned()),
            _ => None,
        };
        let now = effort.now.as_ref();
        let shown = now.map(|now| effort_name(now, now, words));
        let is_ultra = settings.ultracode.and_then(|it| it.is_on) == Some(true);
        let shown = match (shown, is_ultra) {
            (Some(shown), true) => format!("{shown} · {ULTRACODE}"),
            (Some(shown), false) => shown,
            (None, true) => ULTRACODE.to_owned(),
            (None, false) => "–".to_owned(),
        };
        let prefix = Some(Text::EffortIs);
        let pill = pill("effort", Text::ReasoningEffort, prefix, shown, switching);
        let mut groups = choices(&chat, effort, words, |effort| {
            let name = effort_name(effort, effort, words);
            (name, None, Wanted::Effort(effort.clone()))
        });
        let ultracode = settings.ultracode;
        groups.extend(ultracode.map(|it| vec![ultracode_choice(&chat, it, words)]));
        pill.element(groups, words, cx)
    });
    let mode = settings.mode.as_ref().map(|mode| {
        let switching = match &settings.switching {
            Some(Wanted::Mode(mode)) => Some(to(mode_name(*mode, words))),
            _ => None,
        };
        let shown = mode.now.map_or("–", |mode| mode_name(mode, words));
        let prefix = Some(Text::PermissionsAre);
        let id = "permission-mode";
        let pill = pill(id, Text::PermissionMode, prefix, shown.into(), switching);
        let choices = choices(&chat, mode, words, |mode| {
            let told = mode_told(*mode).map(|(_, told)| words.get(told));
            let name = mode_name(*mode, words).to_owned();
            (name, told, Wanted::Mode(*mode))
        });
        pill.element(choices, words, cx)
    });
    [model, effort, mode].into_iter().flatten().collect()
}

struct Offer {
    name: String,
    detail: Option<&'static str>,
    mark: Option<&'static str>,
    is_checked: bool,
    is_disabled: bool,
    act: Action,
}

impl Offer {
    fn choice(&self) -> Choice {
        let act = self.act.clone();
        let choice = Choice::new(self.name.clone())
            .checked(self.is_checked)
            .disabled(self.is_disabled)
            .on_choose(move |_, cx| app::apply_later(act.clone(), cx));
        match (self.detail, self.mark) {
            (Some(detail), _) => choice.detail(detail),
            (None, Some(mark)) => choice.mark(mark),
            (None, None) => choice,
        }
    }
}

fn choices<T: PartialEq>(
    chat: &ChatKey,
    setting: &AgentSetting<T>,
    words: &Words,
    told: impl Fn(&T) -> (String, Option<&'static str>, Wanted),
) -> Vec<Vec<Offer>> {
    let offers = setting.choices.iter().map(|choice| {
        let (name, detail, wanted) = told(choice);
        let is_recommended = setting.recommended.as_ref() == Some(choice);
        Offer {
            name,
            detail,
            mark: is_recommended.then(|| words.get(Text::Recommended)),
            is_checked: setting.now.as_ref() == Some(choice),
            is_disabled: false,
            act: Action::Switch(chat.clone(), wanted),
        }
    });
    let offers: Vec<_> = offers.collect();
    if offers.is_empty() {
        return Vec::new();
    }
    vec![offers]
}

fn ultracode_choice(chat: &ChatKey, ultracode: Ultracode, words: &Words) -> Offer {
    let is_on = ultracode.is_on == Some(true);
    let detail = match ultracode.lock {
        None => Text::UltracodeTold,
        Some(UltracodeLock::Working) => Text::UltracodeWhenDone,
        Some(UltracodeLock::HostTooOld) => Text::UltracodeNeedsUpdate,
        Some(UltracodeLock::Unreadable) => Text::UltracodeUnreadable,
    };
    Offer {
        name: ULTRACODE.to_owned(),
        detail: Some(words.get(detail)),
        mark: None,
        is_checked: is_on,
        is_disabled: ultracode.lock.is_some(),
        act: Action::Switch(chat.clone(), Wanted::Ultracode(!is_on)),
    }
}

impl Pill {
    fn element(self, groups: Vec<Vec<Offer>>, words: &Words, cx: &App) -> AnyElement {
        let quiet = cx.theme().muted_foreground;
        let value = self.switching.clone().unwrap_or(self.shown);
        let label = format!("{}: {value}", words.get(self.name));
        let prefix = self.prefix.filter(|_| self.switching.is_none());
        let content = h_flex()
            .min_w_0()
            .gap(layout::TIGHT_GAP)
            .when(self.switching.is_some(), |content| {
                content.child(Spinner::new().small())
            })
            .children(prefix.map(|prefix| div().text_color(quiet).child(words.get(prefix))))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(value),
            );
        if groups.is_empty() {
            return labelled(self.id, Role::Label, label.into())
                .px(layout::GAP)
                .min_w_0()
                .text_size(layout::BODY_TEXT)
                .when(self.is_disabled, |pill| pill.text_color(quiet))
                .child(content)
                .into_any_element();
        }
        let button = Button::new(self.id)
            .ghost()
            .small()
            .h(layout::COMPOSER_BUTTON)
            .rounded(layout::COMPOSER_BUTTON)
            .accessibility_label(label)
            .disabled(self.is_disabled)
            .child(content)
            .dropdown_caret(true);
        let menu = move |_: &mut _, _: &mut _| {
            let groups = groups.iter().enumerate();
            groups.fold(Menu::new(), |menu, (place, group)| {
                let menu = if place > 0 { menu.separator() } else { menu };
                let offers = group.iter();
                offers.fold(menu, |menu, offer| menu.choice(offer.choice()))
            })
        };
        opens_menu_above(button, menu, cx)
    }
}

fn mode_name(mode: PermissionMode, words: &Words) -> &'static str {
    let name = mode_told(mode).map_or(Text::ModeDontAsk, |(name, _)| name);
    words.get(name)
}

pub fn agent_settings_note(
    state: &State,
    viewer: &Viewer,
    words: &Words,
    cx: &App,
) -> Option<AnyElement> {
    let settings = &state.view(viewer)?.agent_settings;
    let shown = state.chat_in(viewer)?;
    let chat = &shown.key;
    if let Some(told) = &settings.not_switched {
        return Some(not_switched(shown, settings, told, words, cx));
    }
    if !settings.from_next_turn.is_empty() {
        let told = settings.from_next_turn.iter();
        let told = words.sentences(told.map(|wanted| from_next_turn(wanted, words)));
        let note = labelled("settings-next-turn", Role::Status, told.clone().into())
            .px(layout::GAP)
            .child(small_note(&told, cx));
        return Some(note.into_any_element());
    }
    let unreadable = Some(UltracodeLock::Unreadable);
    match settings.lock {
        Some(SettingsLock::HostTooOld) => {
            let mut hosts = state.hosts.iter();
            let host = hosts.find(|host| host.id == *chat.host())?;
            let note = explained_below(
                Icon::new(IconName::Info),
                words.get(Text::UpdateToSwitch),
                &words.about(Text::RunOnNamedHost, &host.name),
                None,
                false,
                cx,
            );
            let command = Command::new("update-to-switch", UPDATE, words);
            Some(
                v_flex()
                    .w_full()
                    .gap(layout::GAP)
                    .child(note)
                    .child(command)
                    .into_any_element(),
            )
        }
        Some(SettingsLock::NeedsAnswer) if !settings.is_empty() => {
            Some(small_note(words.get(Text::AnswerToSwitch), cx).into_any_element())
        }
        None if settings.ultracode.is_some_and(|it| it.lock == unreadable) => {
            Some(small_note(words.get(Text::UltracodeUnreadable), cx).into_any_element())
        }
        _ => None,
    }
}

fn from_next_turn(wanted: &Wanted, words: &Words) -> String {
    let text = match wanted {
        Wanted::Model(_) => Text::ModelFromNextMessage,
        Wanted::Effort(_) => Text::EffortFromNextMessage,
        Wanted::Mode(_) => Text::ModeFromNextMessage,
        Wanted::Ultracode(true) => Text::UltracodeOnFromNextMessage,
        Wanted::Ultracode(false) => Text::UltracodeOffFromNextMessage,
    };
    words.about(text, &wanted_name(wanted, words))
}

fn wanted_name(wanted: &Wanted, words: &Words) -> String {
    match wanted {
        Wanted::Model(model) => model.name.clone(),
        Wanted::Effort(effort) => effort_name(effort, effort, words),
        Wanted::Mode(mode) => mode_name(*mode, words).to_owned(),
        Wanted::Ultracode(_) => ULTRACODE.to_owned(),
    }
}

fn not_switched(
    chat: &Chat,
    settings: &AgentSettings,
    told: &NotSwitched,
    words: &Words,
    cx: &App,
) -> AnyElement {
    let NotSwitched { wanted, why } = told;
    let still = still(settings, wanted, words);
    let is_unsure = match why {
        WhyNotSwitched::OutcomeUnknown => true,
        WhyNotSwitched::NotConfirmed => still.is_none(),
        _ => false,
    };
    let name = wanted_name(wanted, words);
    let title = match wanted {
        Wanted::Ultracode(_) if is_unsure => words.get(Text::MayHaveChangedUltracode).to_owned(),
        _ if is_unsure => words.about(Text::MayHaveSwitched, &name),
        Wanted::Ultracode(_) => still.unwrap_or_else(|| {
            let text = words.get(Text::UltracodeNotChanged);
            text.to_owned()
        }),
        _ => {
            let title = still.unwrap_or_else(|| words.get(Text::NotSwitchedTo).to_owned());
            title.replace("{wanted}", &name)
        }
    };
    let source = chat.source_name();
    let reason = match why {
        WhyNotSwitched::Refused => words.about(Text::SwitchRefusedElsewhere, source),
        WhyNotSwitched::SourceAway => words.about(Text::SwitchSourceAway, source),
        WhyNotSwitched::AgentCannot if !chat.abilities.has_tab => {
            words.get(Text::CannotSwitchThisHere).to_owned()
        }
        why => words.about(reason(wanted, *why), &name),
    };
    let again = why.may_try_again().then(|| {
        let again = Action::Switch(chat.key.clone(), wanted.clone());
        Button::new("switch-again")
            .plain(cx)
            .label(words.get(Text::TryAgain))
            .disabled(!settings.can_switch())
            .on_click(move |_, _, cx| app::apply_later(again.clone(), cx))
    });
    let icon = Icon::new(IconName::TriangleAlert).text_color(cx.theme().danger);
    explained_below(icon, &title, &reason, again, !is_unsure, cx)
}

fn still(settings: &AgentSettings, wanted: &Wanted, words: &Words) -> Option<String> {
    let (text, now) = match wanted {
        Wanted::Model(_) => {
            let model = settings.model.as_ref();
            let now = model.and_then(|model| model.now.as_ref());
            now.map(|model: &Model| (Text::StillUsing, model.name.clone()))?
        }
        Wanted::Effort(_) => {
            let effort = settings.effort.as_ref();
            let now = effort.and_then(|effort| effort.now.as_ref());
            now.map(|now| (Text::StillSetTo, effort_name(now, now, words)))?
        }
        Wanted::Mode(_) => {
            let now = settings.mode.as_ref().and_then(|mode| mode.now);
            now.map(|now| (Text::StillSetTo, mode_name(now, words).to_owned()))?
        }
        Wanted::Ultracode(_) => {
            let text = match settings.ultracode?.is_on? {
                true => Text::UltracodeStillOn,
                false => Text::UltracodeStillOff,
            };
            (text, String::new())
        }
    };
    Some(words.get(text).replace("{now}", &now))
}

fn reason(wanted: &Wanted, why: WhyNotSwitched) -> Text {
    match why {
        WhyNotSwitched::Working if matches!(wanted, Wanted::Model(_)) => Text::SwitchModelWhenDone,
        WhyNotSwitched::Working => Text::SwitchWhenDone,
        WhyNotSwitched::NeedsAnswer => Text::AnswerThenSwitch,
        WhyNotSwitched::NotOffered if matches!(wanted, Wanted::Mode(_)) => Text::ModeNotTurnedOn,
        WhyNotSwitched::NotOffered => Text::SettingNotOffered,
        WhyNotSwitched::AgentCannot => Text::AgentCannotSwitch,
        WhyNotSwitched::InputNotEmpty => Text::TerminalHasDraft,
        WhyNotSwitched::NotConfirmed => Text::SwitchNotConfirmed,
        WhyNotSwitched::ChatChanged => Text::NotSwitchedChatChanged,
        WhyNotSwitched::ReadOnly => Text::TerminalReadOnly,
        WhyNotSwitched::HostTooOld => Text::UltracodeNeedsUpdate,
        WhyNotSwitched::HostBusy => Text::HostBusyHelp,
        WhyNotSwitched::Herdr => Text::HerdrToSwitch,
        WhyNotSwitched::Refused => Text::SwitchRefusedElsewhere,
        WhyNotSwitched::SourceAway => Text::SwitchSourceAway,
        WhyNotSwitched::ChatClosed => Text::ChatClosed,
        WhyNotSwitched::NotSent => Text::NotSwitchedOffline,
        WhyNotSwitched::OutcomeUnknown => Text::MayHaveSwitchedTold,
    }
}

fn explained_below(
    icon: Icon,
    title: &str,
    told: &str,
    next: Option<Button>,
    is_failure: bool,
    cx: &App,
) -> AnyElement {
    let title_color = match is_failure {
        true => cx.theme().danger,
        false => theme::color(Token::Ink, cx),
    };
    h_flex()
        .id("settings-note")
        .role(Role::Status)
        .w_full()
        .min_w_0()
        .items_start()
        .gap(layout::GAP)
        .px(layout::GAP)
        .child(icon.flex_none().mt(layout::TIGHT_GAP))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_color(title_color)
                        .child(heading(title, layout::BODY_TEXT)),
                )
                .child(small_note(told, cx)),
        )
        .children(next)
        .into_any_element()
}
