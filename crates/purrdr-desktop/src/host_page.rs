use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::{Radio, RadioGroup};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IconName};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    Anchor, AnyElement, App, ClickEvent, Context, Div, Entity, FocusHandle, KeyDownEvent,
    Subscription, Window, div, transparent_black,
};
use jiff::ZonedDateTime;
use purrdr_desktop_core::{
    Action, Desktop, Host, HostIcon, HostId, HostNotes, HostPart, HostStatus, State, Text, Token,
    is_host_name, what_works_without_the_host,
};

use crate::controls::{ButtonLook as _, row_button};
use crate::host_status::{on_its_page, told};
use crate::parts::{
    Words, ask_to_remove, card, explained, left_on_host, note, small_note, small_trouble,
};
use crate::system_panels::Question;
use crate::upkeep_parts::doors;
use crate::{
    agents_page, app, backup, connections_page, devices_page, files_page, herdr_page, host_icon,
    host_service_page, layout, notifications_page, shells_page, theme, tools_page,
};

struct Section {
    needs_host: &'static [Text],
    shown: fn(&HostPage, &Shown, &Context<HostPage>) -> Option<AnyElement>,
}

const SECTIONS: &[Section] = &[
    Section {
        needs_host: &[Text::HostService],
        shown: |_, shown, cx| {
            let Shown { state, host, words } = shown;
            let section = host_service_page::entrance(state, host, words, cx);
            section.map(IntoElement::into_any_element)
        },
    },
    Section {
        needs_host: &[Text::Tools],
        shown: |_, shown, cx| {
            let Shown { state, host, words } = shown;
            let section = tools_page::section(state, host, words, cx);
            section.map(IntoElement::into_any_element)
        },
    },
    Section {
        needs_host: &[],
        shown: |_, shown, cx| {
            let section = connections_page::section(shown.state, shown.host, shown.words, cx);
            Some(section.into_any_element())
        },
    },
    Section {
        needs_host: &[],
        shown: |_, shown, cx| {
            let choices = backup::choices(shown.host, shown.words, cx);
            choices.map(IntoElement::into_any_element)
        },
    },
    Section {
        needs_host: &[],
        shown: |_, shown, cx| {
            let Shown { state, host, .. } = shown;
            let index = state.hosts.iter().position(|kept| kept.id == host.id)?;
            let notifies = state.notifies;
            let section = notifications_page::for_one_host(index, host, notifies, shown.words, cx);
            Some(section.into_any_element())
        },
    },
    Section {
        needs_host: &[Text::AgentIntegration, Text::PairedDevices],
        shown: |_, shown, cx| {
            let Shown { state, host, words } = shown;
            let agents = agents_page::entrance(state, host, words, cx)?;
            let devices = devices_page::entrance(state, host, words, cx)?;
            Some(doors([agents, devices], cx).into_any_element())
        },
    },
    Section {
        needs_host: &[Text::FileManagement, Text::LoginShell],
        shown: |_, shown, cx| {
            let Shown { state, host, words } = shown;
            let files = files_page::entrance(state, host, words, cx);
            let shells = shells_page::entrance(state, host, words, cx);
            Some(doors([files, shells], cx).into_any_element())
        },
    },
    Section {
        needs_host: &[],
        shown: |page, shown, cx| Some(page.name_and_icon(shown, cx).into_any_element()),
    },
    Section {
        needs_host: &[],
        shown: |_, shown, cx| {
            let notes = claude_notes(shown.host, shown.words, cx);
            notes.map(IntoElement::into_any_element)
        },
    },
    Section {
        needs_host: &[],
        shown: |_, shown, cx| Some(remove(shown.host, shown.words, cx).into_any_element()),
    },
];

struct Shown<'a> {
    state: &'a State,
    host: &'a Host,
    words: &'a Words,
}

struct Renaming {
    host: HostId,
    input: Entity<InputState>,
    _typed: Subscription,
}

impl Renaming {
    fn can_save(&self, cx: &App) -> bool {
        is_host_name(&self.input.read(cx).value())
    }
}

pub struct HostPage {
    desktop: Entity<Desktop>,
    renaming: Option<Renaming>,
    picks_icon_from: Option<HostIcon>,
    icon_focus: FocusHandle,
    rename_focus: FocusHandle,
}

pub fn shown(state: &State) -> Option<&Host> {
    let shown = state.host_page.as_ref()?;
    state.hosts.iter().find(|host| host.id == *shown)
}

pub fn part(state: &State) -> Option<HostPart> {
    state.host_upkeep.as_ref()?.part.clone()
}

impl HostPage {
    pub fn new(desktop: Entity<Desktop>, cx: &mut Context<Self>) -> Self {
        cx.observe(&desktop, |this, desktop, cx| {
            let shown = &desktop.read(cx).state().host_page;
            let renaming = this.renaming.as_ref();
            if renaming.is_some_and(|renaming| shown.as_ref() != Some(&renaming.host)) {
                this.renaming = None;
            }
            this.picks_icon_from = this.picks_icon_from.filter(|_| shown.is_some());
            cx.notify();
        })
        .detach();
        Self {
            desktop,
            renaming: None,
            picks_icon_from: None,
            icon_focus: cx.focus_handle(),
            rename_focus: cx.focus_handle(),
        }
    }

    fn rename(&mut self, host: &Host, window: &mut Window, cx: &mut Context<Self>) {
        let name = host.name.clone();
        let hint = Text::HostName.in_language(self.desktop.read(cx).state().language);
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(hint)
                .default_value(name)
        });
        input.update(cx, |input, cx| input.focus(window, cx));
        let typed = cx.subscribe_in(&input, window, |this, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } => this.save_name(window, cx),
            _ => cx.notify(),
        });
        self.renaming = Some(Renaming {
            host: host.id.clone(),
            input,
            _typed: typed,
        });
        cx.notify();
    }

    fn save_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(renaming) = &self.renaming else {
            return;
        };
        let name = renaming.input.read(cx).value().to_string();
        if is_host_name(&name) {
            app::apply_later(Action::RenameHost(renaming.host.clone(), name), cx);
            self.stop_renaming(window, cx);
        }
    }

    fn stop_renaming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.renaming = None;
        window.focus(&self.rename_focus, cx);
        cx.notify();
    }

    fn name_and_icon(&self, shown: &Shown, cx: &Context<Self>) -> Div {
        let words = shown.words;
        let renaming = self.renaming.as_ref();
        let is_blank = renaming.is_some_and(|renaming| !renaming.can_save(cx));
        let name = match &self.renaming {
            Some(renaming) => new_name(renaming, words, cx),
            None => {
                let host = shown.host.clone();
                row(Text::HostName, words)
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(cx.theme().muted_foreground)
                            .child(host.name.clone()),
                    )
                    .child(
                        row_button("rename-host", cx)
                            .track_focus(&self.rename_focus)
                            .flex_none()
                            .label(words.get(Text::Rename))
                            .accessibility_label(words.about(Text::RenameHost, &host.name))
                            .disabled(host.status == HostStatus::Removing)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.rename(&host, window, cx);
                            })),
                    )
            }
        };
        let icon = row(Text::HostIcon, words)
            .border_t_1()
            .border_color(cx.theme().border)
            .child(self.icon_button(shown.host, words, cx));
        v_flex()
            .w_full()
            .gap(layout::GAP)
            .child(card(cx).py_0().child(name).child(icon))
            .when(is_blank, |shown| {
                shown.child(note(words.get(Text::NameRules), cx))
            })
    }

    fn icon_button(&self, host: &Host, words: &Words, cx: &Context<Self>) -> Popover {
        let name = host_icon::name(host.icon, words);
        let button = Button::new("host-icon")
            .ghost()
            .h_auto()
            .px(layout::TIGHT_GAP)
            .accessibility_label(words.about(Text::HostIconIs, name))
            .disabled(host.status == HostStatus::Removing)
            .child(
                h_flex()
                    .gap(layout::GAP)
                    .text_color(cx.theme().muted_foreground)
                    .child(host_icon::badge(host.icon, layout::SMALL_HOST_ICON, cx))
                    .child(name)
                    .child(Icon::new(IconName::ChevronsUpDown).size(layout::POP_UP_ARROWS)),
            );
        let (view, words) = (cx.entity(), *words);
        let (id, chosen) = (host.id.clone(), host.icon);
        let focus = (
            self.picks_icon_from.unwrap_or(chosen),
            self.icon_focus.clone(),
        );
        Popover::new("host-icons")
            .anchor(Anchor::BottomRight)
            .open(self.picks_icon_from.is_some())
            .track_focus(&self.icon_focus)
            .on_open_change(cx.listener(move |this, is_open: &bool, _, cx| {
                this.picks_icon_from = is_open.then_some(chosen);
                cx.notify();
            }))
            .trigger(button)
            .content(move |_, window, cx| icons(&id, chosen, &focus, &view, &words, window, cx))
    }
}

fn icons(
    host: &HostId,
    chosen: HostIcon,
    (first, focus): &(HostIcon, FocusHandle),
    view: &Entity<HostPage>,
    words: &Words,
    window: &Window,
    cx: &App,
) -> RadioGroup {
    let by_keyboard = window.last_input_was_keyboard();
    let choices = HostIcon::ALL.map(|icon| {
        let is_chosen = icon == chosen;
        let name = host_icon::name(icon, words);
        let (host, view) = (host.clone(), view.clone());
        let ring = if is_chosen {
            theme::color(Token::AccentText, cx)
        } else {
            transparent_black()
        };
        Radio::new(format!("host-icon-{}", icon.saved_as()))
            .checked(is_chosen)
            .accessibility_label(name)
            .when(icon == *first, |choice| choice.track_focus(focus))
            .on_change(move |_, event, _, cx| {
                if matches!(event, ClickEvent::Mouse(_)) {
                    view.update(cx, |view, cx| {
                        view.picks_icon_from = None;
                        cx.notify();
                    });
                }
                app::apply_later(Action::ChooseHostIcon(host.clone(), icon), cx);
            })
            .flex()
            .flex_col()
            .items_center()
            .gap(layout::SEARCH_GAP)
            .py(layout::PINNED_INSET)
            .rounded(layout::CONTROL_RADIUS)
            .text_size(layout::SMALL_TEXT)
            .when(is_chosen && by_keyboard, |choice| {
                choice.bg(theme::color(Token::PressedWash, cx))
            })
            .child(
                host_icon::choice(icon, layout::HOST_ICON_CHOICE, cx)
                    .border_2()
                    .border_color(ring),
            )
            .child(name)
    });
    RadioGroup::new("host-icon-choices")
        .aria_label(words.get(Text::HostIcon))
        .grid()
        .grid_cols(layout::HOST_ICON_COLUMNS)
        .w(layout::HOST_ICON_CHOICE_WIDTH * f32::from(layout::HOST_ICON_COLUMNS))
        .children(choices)
}

fn new_name(renaming: &Renaming, words: &Words, cx: &Context<HostPage>) -> Div {
    h_flex()
        .w_full()
        .gap(layout::GAP)
        .py(layout::GAP)
        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
            if event.keystroke.key == "escape" {
                this.stop_renaming(window, cx);
            }
        }))
        .child(
            Input::new(&renaming.input)
                .id("new-host-name")
                .aria_label(words.get(Text::HostName)),
        )
        .child(
            Button::new("cancel-renaming")
                .plain(cx)
                .label(words.get(Text::Cancel))
                .on_click(cx.listener(|this, _, window, cx| this.stop_renaming(window, cx))),
        )
        .child(
            Button::new("save-host-name")
                .main(cx)
                .label(words.get(Text::Save))
                .disabled(!renaming.can_save(cx))
                .on_click(cx.listener(|this, _, window, cx| this.save_name(window, cx))),
        )
}

fn row(name: Text, words: &Words) -> Div {
    h_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .py(layout::GAP)
        .child(div().flex_1().flex_shrink_0().child(words.get(name)))
}

fn claude_notes(host: &Host, words: &Words, cx: &App) -> Option<Div> {
    let notes = host.notes?;
    let can_undo = matches!(
        notes,
        HostNotes::Changed { can_undo: true }
            | HostNotes::NotUndone { can_undo: true }
            | HostNotes::MayBeUndone { can_undo: true }
    );
    let told = match notes {
        HostNotes::Undoing => Text::UndoingChanges,
        HostNotes::Changed { .. } | HostNotes::NotUndone { .. } | HostNotes::MayBeUndone { .. } => {
            Text::ClaudeNotesTold
        }
    };
    let (id, words) = (host.id.clone(), *words);
    let undo = row_button("undo-notes", cx)
        .flex_none()
        .label(words.asking(Text::UndoChanges, cx))
        .disabled(!can_undo)
        .on_click(move |_, window, cx| {
            let id = id.clone();
            Question::new(
                words.get(Text::UndoNoteChanges),
                words.get(Text::UndoNoteChangesTold),
                words.get(Text::Undo),
            )
            .or(words.get(Text::Cancel))
            .ask(window, cx, move |_, cx| {
                app::apply_later(Action::UndoNotes(id.clone()), cx);
            });
        });
    let failed = match notes {
        HostNotes::NotUndone { .. } => Some(Text::NotesNotUndone),
        HostNotes::MayBeUndone { .. } => Some(Text::NotesMayBeUndone),
        HostNotes::Changed { .. } | HostNotes::Undoing => None,
    };
    let row = h_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .py(layout::GAP)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(words.get(Text::ClaudeNotes))
                .child(small_note(words.get(told), cx))
                .children(failed.map(|why| small_trouble(words.get(why), cx))),
        )
        .child(undo);
    Some(card(cx).py_0().child(row))
}

pub fn remove(host: &Host, words: &Words, cx: &App) -> Button {
    let (host, words) = (host.clone(), *words);
    let label = words.asking(Text::RemoveHostEllipsis, cx);
    Button::new("remove-host")
        .plain(cx)
        .text_color(cx.theme().danger)
        .label(words.asking(Text::RemoveThisHost, cx))
        .accessibility_label(label.replace("{name}", &host.name))
        .disabled(host.status == HostStatus::Removing)
        .on_click(move |_, window, cx| {
            let title = words.about(Text::AskToRemove, &host.name);
            let told = words.get(Text::WhatRemovingDoes).to_owned();
            let remove = Action::RemoveHost(host.id.clone());
            ask_to_remove(title, told, remove, words, window, cx);
        })
}

fn head(host: &Host, words: &Words, cx: &App) -> Div {
    let status = on_its_page(host, &ZonedDateTime::now(), words).element(cx);
    let id = host.id.clone();
    h_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .child(host_icon::badge(host.icon, layout::BIG_HOST_ICON, cx))
        .child(status)
        .when(host.read_only, |head| {
            head.child(
                h_flex()
                    .flex_none()
                    .gap(layout::TAG_GAP)
                    .child(Icon::new(MoreIcons::Lock).size(layout::MUTED_ICON))
                    .child(note(words.get(Text::ReadOnly), cx)),
            )
        })
        .child(div().flex_1())
        .when(backup::can_retry(host), |head| {
            head.child(
                Button::new("try-shown-host")
                    .main(cx)
                    .flex_none()
                    .label(words.get(Text::TryAgain))
                    .accessibility_label(words.about(Text::TryHostAgain, &host.name))
                    .on_click(move |_, _, cx| {
                        app::apply_later(Action::TryHostAgain(id.clone()), cx);
                    }),
            )
        })
}

fn explanation(host: &Host) -> Option<Text> {
    let told = told(host);
    if host.nothing_works() {
        return Some(Text::NothingWorks);
    }
    let is_told_below = host.trouble_of(&host.method_in_use().id).is_some();
    (told.hint.is_some() && told.troubled && !is_told_below).then_some(told.help)
}

fn hindrance(host: &Host, words: &Words, cx: &App) -> Option<Div> {
    let (told, quiet) = (told(host), cx.theme().muted_foreground);
    if host.is_reached {
        return host.read_only.then(|| {
            let title = words.get(Text::ReadOnlyDevice);
            let why = words.get(Text::WhyReadOnly);
            explained(MoreIcons::Lock, quiet, title, why, None, cx)
        });
    }
    let needing = SECTIONS.iter().flat_map(|section| section.needs_host);
    let needing: Vec<_> = needing.copied().collect();
    let title = words.get(Text::CannotConnectToHost);
    let what_works = what_works_without_the_host(&needing, words.0);
    let failed_before = host.trouble_of(&host.method_in_use().id).is_some();
    (failed_before || told.troubled && told.hint.is_some())
        .then(|| explained(IconName::Info, quiet, title, &what_works, None, cx))
}

impl Render for HostPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state().clone();
        let words = Words(state.language);
        let page = v_flex().w_full().items_start().gap(layout::GUIDE_GAP);
        let Some(host) = shown(&state) else {
            return page;
        };
        let shown = Shown {
            state: &state,
            host,
            words: &words,
        };
        let left = state.left_on_host.as_ref();
        if let Some(upkeep) = &state.host_upkeep
            && let Some(part) = &upkeep.part
        {
            return page.child(match part {
                HostPart::HostService => host_service_page::page(&state, host, upkeep, &words, cx),
                HostPart::Herdr => herdr_page::page(host, upkeep, &words, cx),
                HostPart::Tool(id) => tools_page::page(host, upkeep, id, &words, cx),
                HostPart::Agents => agents_page::page(host, upkeep, &words, cx),
                HostPart::Devices => devices_page::page(&state, host, upkeep, &words, cx),
                HostPart::Files => files_page::page(&state, host, &words, cx),
                HostPart::Shells => shells_page::page(&state, host, &words, cx),
            });
        }
        page.child(head(host, &words, cx))
            .children(explanation(host).map(|told| note(words.get(told), cx)))
            .children(hindrance(host, &words, cx))
            .children(backup::notice(host, &words, cx))
            .children(
                SECTIONS
                    .iter()
                    .filter_map(|section| (section.shown)(self, &shown, cx)),
            )
            .children(left.map(|left| left_on_host(left, &words, cx)))
    }
}
