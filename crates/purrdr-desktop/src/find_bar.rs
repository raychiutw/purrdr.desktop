use std::ops::Range;

use gpui_kit::base::SelectableText;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Div, Entity, FontWeight, HighlightStyle, Hsla, Pixels, Role, SharedString,
    combine_highlights, div,
};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use purrdr_desktop_core::{
    ConversationSearch, FindingProgress, HitPlace, RowId, Text, Token, ViewAct, Viewer, matches_in,
    told_date,
};

use crate::controls::{ButtonLook as _, capsule, round_button};
use crate::parts::{Words, labelled, text_button};
use crate::{app, layout, theme};

pub const CONTEXT: &str = "FindBar";
const OTHERS: f32 = 0.4;

pub fn find_bar(
    finding: &ConversationSearch,
    input: &Entity<InputState>,
    viewer: &Viewer,
    is_connected: bool,
    words: &Words,
    cx: &App,
) -> Div {
    let count = counted(finding, is_connected, words);
    let quiet = cx.theme().muted_foreground;
    let field = Input::new(input)
        .id("find-in-chat")
        .aria_label(words.get(Text::Find))
        .prefix(Icon::new(IconName::Search).small().text_color(quiet))
        .when_some(count, |field, count| {
            let count = SharedString::from(count);
            field.suffix(
                labelled("find-count", Role::Status, count.clone())
                    .text_size(layout::LAST_MESSAGE_TEXT)
                    .text_color(quiet)
                    .child(count),
            )
        });
    let steps = |id: &'static str, icon: IconName, name: Text, act: ViewAct| {
        let viewer = viewer.clone();
        round_button(Button::new(id).icon(icon), false, cx)
            .accessibility_label(words.get(name))
            .tooltip(words.get(name))
            .disabled(finding.count() == 0)
            .on_click(move |_, _, cx| app::act_later(&viewer, act.clone(), cx))
    };
    let leaves = viewer.clone();
    v_flex()
        .flex_none()
        .w_full()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            h_flex()
                .w_full()
                .gap(layout::GAP)
                .px(layout::WIDE_GAP)
                .py(layout::GAP)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(capsule(field, cx).h(layout::SEARCH_HEIGHT)),
                )
                .child(steps(
                    "find-previous",
                    IconName::ChevronUp,
                    Text::FindPrevious,
                    ViewAct::FindPrevious,
                ))
                .child(steps(
                    "find-next",
                    IconName::ChevronDown,
                    Text::FindNext,
                    ViewAct::FindNext,
                ))
                .child(
                    Button::new("find-done")
                        .plain(cx)
                        .h(layout::CONTROL_SIZE)
                        .label(words.get(Text::FindDone))
                        .on_click(move |_, window, cx| app::leave_finding(&leaves, window, cx)),
                ),
        )
        .children(how_far(finding, viewer, is_connected, words, cx))
}

fn counted(finding: &ConversationSearch, is_connected: bool, words: &Words) -> Option<String> {
    if finding.text().is_empty() {
        return None;
    }
    let looks = is_connected && finding.progress() == FindingProgress::Looking;
    let Some(number) = finding.number() else {
        return (!looks).then(|| words.get(Text::NothingFound).to_owned());
    };
    let text = if looks {
        Text::FoundSoFar
    } else {
        Text::FoundAt
    };
    let told = words.get(text).replace("{number}", &number.to_string());
    Some(told.replace("{count}", &finding.count().to_string()))
}

fn how_far(
    finding: &ConversationSearch,
    viewer: &Viewer,
    is_connected: bool,
    words: &Words,
    cx: &App,
) -> Option<AnyElement> {
    if finding.text().is_empty() {
        return None;
    }
    let day = finding.reached().map(|at| {
        let date = |at: Timestamp| at.to_zoned_datetime(TimeZone::system()).date();
        told_date(date(at), date(Timestamp::now()), words.0)
    });
    let (known, unknown, next, act) = match finding.progress() {
        FindingProgress::Finished => return None,
        FindingProgress::Looking if is_connected => (
            Text::LookingFurtherBack,
            Text::LookingForEarlier,
            Text::StopLooking,
            ViewAct::StopFinding,
        ),
        FindingProgress::Looking | FindingProgress::Stopped => (
            Text::OnlyLookedBackTo,
            Text::OnlyPartWasSearched,
            Text::KeepLooking,
            ViewAct::GoOnFinding,
        ),
    };
    let looks = act == ViewAct::StopFinding;
    let told = SharedString::from(match day {
        Some(day) => words.get(known).replace("{day}", &day),
        None => words.get(unknown).to_owned(),
    });
    let quiet = cx.theme().muted_foreground;
    let mark = if looks {
        Spinner::new().xsmall().color(quiet).into_any_element()
    } else {
        Icon::new(IconName::TriangleAlert)
            .xsmall()
            .text_color(theme::color(Token::StatusNeedsYou, cx))
            .into_any_element()
    };
    let viewer = viewer.clone();
    let line = h_flex()
        .w_full()
        .gap(layout::GAP)
        .px(layout::PAGE_INSET)
        .pb(layout::GAP)
        .child(
            labelled("find-progress", Role::Status, told.clone())
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(layout::GAP)
                .when(looks, |line| line.text_color(quiet))
                .child(mark)
                .child(div().min_w_0().child(told)),
        )
        .when(is_connected, |line| {
            line.child(
                text_button("find-further", theme::color(Token::AccentText, cx), cx)
                    .flex_none()
                    .label(words.get(next))
                    .on_click(move |_, _, cx| app::act_later(&viewer, act.clone(), cx)),
            )
        });
    Some(line.into_any_element())
}

pub fn nothing_found(finding: &ConversationSearch, words: &Words, cx: &App) -> Option<AnyElement> {
    let is_empty = finding.text().is_empty() || finding.count() > 0;
    if is_empty || finding.progress() != FindingProgress::Finished {
        return None;
    }
    let title = words
        .get(Text::NothingFoundFor)
        .replace("{text}", finding.text());
    let told = words.get(Text::WholeChatWasSearched);
    let label = SharedString::from(format!("{title}, {told}"));
    let shown = labelled("nothing-found", Role::Status, label)
        .flex()
        .flex_col()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .items_center()
        .text_center()
        .gap(layout::GAP)
        .px(layout::PAGE_INSET)
        .py(layout::PAGE_INSET)
        .bg(cx.theme().background)
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(SharedString::from(title)),
        )
        .child(div().text_color(cx.theme().muted_foreground).child(told));
    Some(shown.into_any_element())
}

pub struct HitMark {
    pub range: Range<usize>,
    pub is_current: bool,
}

pub fn marks(
    text: &str,
    finding: Option<&ConversationSearch>,
    row: &RowId,
    place: HitPlace,
) -> Vec<HitMark> {
    let Some(finding) = finding else {
        return Vec::new();
    };
    let current = finding.current();
    let current = current.filter(|hit| hit.row == *row && hit.place == place);
    let found = matches_in(text, finding.text()).into_iter().enumerate();
    let marks = found.map(|(nth, range)| HitMark {
        range,
        is_current: current.is_some_and(|current| current.nth == nth),
    });
    marks.collect()
}

impl HitMark {
    pub fn colors(&self, is_mine: bool, cx: &App) -> (Hsla, Hsla) {
        let (fill, strength, text) = match (self.is_current, is_mine) {
            (true, true) => (Token::Page, 1., Token::AccentText),
            (true, false) => (Token::SelectedFill, 1., Token::OnFill),
            (false, true) => (Token::Page, OTHERS, Token::OnBubbleUser),
            (false, false) => (Token::Accent, OTHERS, Token::OnBubbleAgent),
        };
        let fill = theme::color(fill, cx).opacity(strength);
        (fill, theme::color(text, cx))
    }

    pub fn edges(cx: &App) -> [(Pixels, Pixels, Hsla); 2] {
        [
            (
                layout::HIT_EDGE_GAP,
                layout::HIT_EDGE_GAP,
                theme::color(Token::Page, cx),
            ),
            (
                layout::HIT_EDGE_REACH,
                layout::HIT_EDGE,
                theme::color(Token::AccentText, cx),
            ),
        ]
    }

    pub fn style(&self, is_mine: bool, cx: &App) -> (Range<usize>, HighlightStyle) {
        let (fill, text) = self.colors(is_mine, cx);
        let style = HighlightStyle {
            color: Some(text),
            background_color: Some(fill),
            font_weight: self.is_current.then_some(FontWeight::BOLD),
            ..HighlightStyle::default()
        };
        (self.range.clone(), style)
    }
}

pub fn marked(
    text: SelectableText,
    colors: Vec<(Range<usize>, HighlightStyle)>,
    marks: &[HitMark],
    is_mine: bool,
    cx: &App,
) -> SelectableText {
    let current = marks.iter().find(|mark| mark.is_current);
    let marks = marks.iter().map(|mark| mark.style(is_mine, cx));
    let text = text.highlights(combine_highlights(colors, marks));
    match current {
        Some(current) => text.reveal_range(current.range.clone()),
        None => text,
    }
}
