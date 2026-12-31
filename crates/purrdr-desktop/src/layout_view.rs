use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Div, ElementId, Entity, FocusHandle, FontWeight, Pixels, Role,
    SharedString, Size, Window, div, px, relative, size,
};
use purrdr_desktop_core::{
    Action, ChatStatus, Columns, Desktop, HostStatus, LayoutStage, PaneCard, PaneId, PanePosition,
    PaneRuns, State, TabLayout, Text, Token, Toward,
};

use crate::chat_list::{badge, status_name};
use crate::controls::ButtonLook as _;
use crate::host_status::about_herdr;
use crate::keys::{LeaveLayout, OpenPane, PaneAbove, PaneBelow, PaneToLeft, PaneToRight};
use crate::parts::{Command, UPDATE, Words, heading, note};
use crate::system::habits;
use crate::{app, layout, theme};

pub const CONTEXT: &str = "Layout";
pub const PAGE: &str = "LayoutPage";

pub struct LayoutView {
    desktop: Entity<Desktop>,
    focus: FocusHandle,
    pointed: Option<PaneId>,
}

impl LayoutView {
    pub fn new(desktop: Entity<Desktop>, cx: &mut Context<Self>) -> Self {
        cx.observe(&desktop, |this, desktop, cx| {
            if desktop.read(cx).state().layout().is_none() {
                this.pointed = None;
            }
            cx.notify();
        })
        .detach();
        Self {
            desktop,
            focus: cx.focus_handle().tab_stop(true),
            pointed: None,
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }

    fn pointed<'a>(&self, layout: &'a TabLayout) -> Option<&'a PaneCard> {
        let panes = layout.panes();
        let pointed = panes
            .iter()
            .find(|card| Some(&card.pane) == self.pointed.as_ref());
        let current = panes.iter().find(|card| card.is_current);
        pointed.or(current).or(panes.first())
    }

    fn go(&mut self, toward: Toward, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let next = state.layout().and_then(|layout| {
            let from = &self.pointed(layout)?.pane;
            layout.next(from, toward).or(Some(from)).cloned()
        });
        self.pointed = next.or(self.pointed.take());
        cx.notify();
    }

    fn open_pointed(&mut self, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let pointed = state.layout().and_then(|layout| self.pointed(layout));
        if let Some(pane) = pointed.map(|card| card.pane.clone()) {
            app::open_to_write(Action::OpenPane(pane), cx);
        }
    }

    fn panes(
        &self,
        shown: &TabLayout,
        panes: &[PaneCard],
        room: Size<Pixels>,
        words: &Words,
        cx: &mut Context<Self>,
    ) -> Div {
        let pointed = self.pointed(shown).map(|card| card.pane.clone());
        let cards = panes.iter().enumerate().map(|(place, shown)| {
            let is_pointed = pointed.as_ref() == Some(&shown.pane);
            card(shown, is_pointed, (place + 1, panes.len()), words, cx)
        });
        let list = div()
            .id("panes")
            .role(Role::ListBox)
            .aria_label(words.get(Text::ChoosePane))
            .test_support()
            .track_focus(&self.focus)
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &PaneToLeft, _, cx| this.go(Toward::Left, cx)))
            .on_action(cx.listener(|this, _: &PaneToRight, _, cx| this.go(Toward::Right, cx)))
            .on_action(cx.listener(|this, _: &PaneAbove, _, cx| this.go(Toward::Up, cx)))
            .on_action(cx.listener(|this, _: &PaneBelow, _, cx| this.go(Toward::Down, cx)))
            .on_action(cx.listener(|this, _: &OpenPane, _, cx| this.open_pointed(cx)))
            .relative()
            .flex_none()
            .w(room.width)
            .h(room.height)
            .children(cards);
        middle()
            .child(list)
            .child(note(words.get(Text::ChoosePane), cx))
    }
}

impl Render for LayoutView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state().clone();
        let words = Words(state.language);
        let shown = state.layout().map(|shown| match &shown.stage {
            LayoutStage::Shown(panes) => {
                let room = room(&state, shown.aspect, window, cx);
                self.panes(shown, panes, room, &words, cx)
            }
            LayoutStage::Loading => middle()
                .track_focus(&self.focus)
                .child(note(words.get(Text::LoadingLayout), cx)),
            LayoutStage::Unreadable => {
                unreadable(&state, shown, &words, cx).track_focus(&self.focus)
            }
            LayoutStage::HostTooOld => {
                let mut hosts = state.hosts.iter();
                let host = hosts.find(|host| host.id == shown.host);
                let host = host.map(|host| words.about(Text::RunOnNamedHost, &host.name));
                middle()
                    .track_focus(&self.focus)
                    .child(heading(
                        words.get(Text::UpdateToShowLayout),
                        layout::BODY_TEXT,
                    ))
                    .children(host.map(|told| note(&told, cx)))
                    .child(
                        div()
                            .w_full()
                            .max_w(layout::GUIDE_WIDTH)
                            .child(Command::new("update-command", UPDATE, &words)),
                    )
            }
        });
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_size(layout::BODY_TEXT)
            .pt(habits(cx).title_bar_height)
            .key_context(PAGE)
            .on_action(|_: &LeaveLayout, _, cx| app::apply_later(Action::LeaveLayout, cx))
            .child(
                div()
                    .flex_none()
                    .w_full()
                    .border_t_1()
                    .border_color(cx.theme().border),
            )
            .children(shown)
    }
}

fn middle() -> Div {
    v_flex()
        .flex_1()
        .min_h_0()
        .w_full()
        .items_center()
        .justify_center()
        .text_center()
        .gap(layout::WIDE_GAP)
        .px(layout::PAGE_INSET)
}

fn room(state: &State, aspect: f32, window: &Window, cx: &App) -> Size<Pixels> {
    let viewport = window.viewport_size();
    let panes = state.panes(Columns::for_width(viewport.width.as_f32()));
    let sidebar = if panes.sidebar {
        px(state.sidebar_width)
    } else {
        px(0.)
    };
    let around = layout::PANES_INSET * 2.;
    let below = habits(cx).title_bar_height + layout::PANES_INSET * 2.;
    let width = (viewport.width - sidebar - around).clamp(layout::LEAST_PANES, layout::MOST_PANES);
    let height = (viewport.height - below).max(layout::LEAST_PANES);
    let wide = height.as_f32() * aspect;
    if wide < width.as_f32() {
        size(px(wide), height)
    } else {
        size(width, px(width.as_f32() / aspect))
    }
}

fn card(
    shown: &PaneCard,
    is_pointed: bool,
    (number, count): (usize, usize),
    words: &Words,
    cx: &App,
) -> AnyElement {
    let quiet = cx.theme().muted_foreground;
    let (icon, name, status, told) = match &shown.runs {
        PaneRuns::Agent {
            name,
            status,
            last_message,
        } => (
            badge(*status, cx),
            name.clone().unwrap_or_else(|| "Agent".to_owned()),
            status_name(*status).map(|name| (words.get(name), status_color(*status, cx))),
            last_message.clone(),
        ),
        PaneRuns::Terminal { title, folder } => (
            Some(
                Icon::new(MoreIcons::SquareTerminal)
                    .size(layout::BASE_TEXT)
                    .text_color(quiet)
                    .into_any_element(),
            ),
            words.get(Text::Terminal).to_owned(),
            None,
            title.as_ref().or(folder.as_ref()).cloned(),
        ),
    };
    let is_agent = matches!(shown.runs, PaneRuns::Agent { .. });
    let fill = if is_agent {
        Token::SurfaceSelected
    } else {
        Token::SurfaceInset
    };
    let place = words.get(Text::PaneOf);
    let place = place
        .replace("{number}", &number.to_string())
        .replace("{count}", &count.to_string());
    let position = words.get(position_name(shown.share.position()));
    let label = [
        Some(name.as_str()),
        status.map(|(name, _)| name),
        told.as_deref(),
        Some(position),
        Some(&place),
    ];
    let label = label.into_iter().flatten().collect::<Vec<_>>().join(", ");
    let pane = shown.pane.clone();
    let accent = theme::color(Token::AccentText, cx);
    let radius = habits(cx).card_radius;
    let body = v_flex()
        .size_full()
        .overflow_hidden()
        .gap(layout::TAG_GAP)
        .p(layout::CARD_INSET)
        .rounded(radius)
        .border_1()
        .border_color(cx.theme().border)
        .bg(theme::color(fill, cx))
        .text_left()
        .child(
            h_flex()
                .gap(layout::GAP)
                .children(icon)
                .child(line(name).font_weight(FontWeight::SEMIBOLD)),
        )
        .children(status.map(|(name, color)| {
            line(name.to_owned())
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color)
        }))
        .children(told.map(|told| line(told).text_color(quiet)));
    div()
        .id(ElementId::Name(shown.pane.as_str().to_owned().into()))
        .role(Role::ListBoxOption)
        .aria_label(label)
        .aria_selected(is_pointed)
        .test_support()
        .absolute()
        .left(relative(shown.share.left))
        .top(relative(shown.share.top))
        .w(relative(shown.share.width))
        .h(relative(shown.share.height))
        .p(layout::TIGHT_GAP)
        .rounded(radius + layout::TIGHT_GAP)
        .border_2()
        .border_color(if is_pointed {
            accent
        } else {
            gpui_kit::transparent_black()
        })
        .child(body)
        .on_click(move |_, _, cx| app::open_to_write(Action::OpenPane(pane.clone()), cx))
        .into_any_element()
}

fn line(text: impl Into<SharedString>) -> Div {
    div().min_w_0().truncate().child(text.into())
}

fn status_color(status: ChatStatus, cx: &App) -> gpui_kit::Hsla {
    match status {
        ChatStatus::NeedsYou => theme::color(Token::StatusNeedsYou, cx),
        ChatStatus::Working => theme::color(Token::StatusWorking, cx),
        _ => cx.theme().muted_foreground,
    }
}

fn position_name(position: PanePosition) -> Text {
    match position {
        PanePosition::Whole => Text::PaneWhole,
        PanePosition::Left => Text::PaneLeft,
        PanePosition::Right => Text::PaneRight,
        PanePosition::Top => Text::PaneTop,
        PanePosition::Bottom => Text::PaneBottom,
        PanePosition::TopLeft => Text::PaneTopLeft,
        PanePosition::TopRight => Text::PaneTopRight,
        PanePosition::BottomLeft => Text::PaneBottomLeft,
        PanePosition::BottomRight => Text::PaneBottomRight,
        PanePosition::Middle => Text::PaneMiddle,
    }
}

fn unreadable(state: &State, shown: &TabLayout, words: &Words, cx: &App) -> Div {
    let host = state.hosts.iter().find(|host| host.id == shown.host);
    let away = host.filter(|host| host.herdr_status() != HostStatus::Connected);
    let help = away.map_or(Text::LayoutUnreadableTold, |host| about_herdr(host).help);
    let icon = Icon::new(IconName::TriangleAlert)
        .size(layout::STEP_SIZE)
        .text_color(cx.theme().danger);
    middle()
        .child(icon)
        .child(heading(
            words.get(Text::LayoutUnreadable),
            layout::BODY_TEXT,
        ))
        .child(note(words.get(help), cx))
        .child(
            Button::new("read-layout-again")
                .plain(cx)
                .label(words.get(Text::TryAgain))
                .on_click(|_, _, cx| app::apply_later(Action::ReadLayoutAgain, cx)),
        )
}
