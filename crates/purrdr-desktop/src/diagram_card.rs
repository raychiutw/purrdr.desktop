use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, ObjectFit, Role, SharedString, Window, div, img};
use purrdr_desktop_core::{DrawTrouble, Drawable, Text, Token};

use crate::drawings::DrawLook;
use crate::parts::{CopyButton, CopyLook, Words, labelled};
use crate::system::habits;
use crate::{layout, theme};

pub type OnEnlarge = Rc<dyn Fn(&mut Window, &mut App)>;

const MERMAID: &str = "Mermaid";

pub fn diagram_card(
    id: &SharedString,
    diagram: &Drawable,
    look: &DrawLook,
    source: Option<AnyElement>,
    enlarge: OnEnlarge,
    words: &Words,
    cx: &App,
) -> AnyElement {
    let quiet = cx.theme().muted_foreground;
    let label = format!("{MERMAID}: {}", diagram.source());
    let enlarged = enlarge.clone();
    let larger = matches!(look, DrawLook::Drawn(_)).then(|| {
        Button::new(named(id, "enlarge"))
            .ghost()
            .small()
            .flex_none()
            .icon(IconName::Search)
            .text_color(theme::color(Token::AccentText, cx))
            .label(words.get(Text::Enlarge))
            .accessibility_label(words.get(Text::EnlargeDiagram))
            .on_click(move |_, window, cx| enlarged(window, cx))
    });
    let body = match look {
        DrawLook::Drawing => v_flex()
            .w_full()
            .h(layout::DIAGRAM_ROOM)
            .items_center()
            .justify_center()
            .child(
                labelled(
                    named(id, "drawing"),
                    Role::Status,
                    words.get(Text::DrawingDiagram).into(),
                )
                .flex()
                .items_center()
                .gap(layout::GAP)
                .text_color(quiet)
                .child(Spinner::new().xsmall().color(quiet))
                .child(words.get(Text::DrawingDiagram)),
            )
            .into_any_element(),
        DrawLook::Drawn(drawn) => h_flex()
            .w_full()
            .justify_center()
            .py(layout::WIDE_GAP)
            .child(
                img(drawn.picture.clone())
                    .w(drawn.size.width)
                    .max_w_full()
                    .max_h(layout::TALLEST_DIAGRAM)
                    .aspect_ratio(drawn.size.width / drawn.size.height)
                    .object_fit(ObjectFit::Contain),
            )
            .into_any_element(),
        DrawLook::Failed(trouble) => {
            warned(id, words.get(told(diagram, *trouble)), cx).into_any_element()
        }
    };
    card(id, MERMAID, label, diagram, larger, words, cx)
        .child(body)
        .children(source)
        .into_any_element()
}

pub fn failed_formula(
    id: &SharedString,
    formula: &Drawable,
    trouble: DrawTrouble,
    source: AnyElement,
    words: &Words,
    cx: &App,
) -> AnyElement {
    let name = words.get(Text::Formula);
    let label = format!("{name}: {}", formula.source());
    card(id, name, label, formula, None, words, cx)
        .child(warned(id, words.get(told(formula, trouble)), cx))
        .child(source)
        .into_any_element()
}

fn told(what: &Drawable, trouble: DrawTrouble) -> Text {
    match (what, trouble) {
        (Drawable::Formula(_), _) => Text::FormulaNotTypeset,
        (_, DrawTrouble::Mistake) => Text::DiagramHasMistake,
        (_, DrawTrouble::TooLarge) => Text::DiagramTooLarge,
        (_, DrawTrouble::TookTooLong) => Text::DiagramTookTooLong,
        (_, DrawTrouble::Unsupported) => Text::DiagramNotSupported,
    }
}

fn card(
    id: &SharedString,
    name: &'static str,
    label: String,
    what: &Drawable,
    larger: Option<Button>,
    words: &Words,
    cx: &App,
) -> impl ParentElement + Styled + IntoElement + use<> {
    let source = what.source().to_owned();
    labelled(id.clone(), Role::Group, label.into())
        .flex()
        .flex_col()
        .flex_none()
        .w(layout::SAID_WIDTH)
        .overflow_hidden()
        .rounded(habits(cx).card_radius)
        .bg(theme::color(Token::SurfaceRaised, cx))
        .px(layout::WIDE_GAP)
        .py(layout::GAP)
        .gap(layout::TIGHT_GAP)
        .child(
            h_flex()
                .gap(layout::GAP)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(layout::SMALL_TEXT)
                        .text_color(cx.theme().muted_foreground)
                        .child(name),
                )
                .children(larger)
                .child(CopyButton::new(
                    named(id, "copy-source"),
                    Text::CopySource,
                    CopyLook::Beside(words.get(Text::CopySource)),
                    words,
                    move |_| Some(source.clone()),
                )),
        )
}

fn warned(id: &SharedString, told: &'static str, cx: &App) -> impl IntoElement + use<> {
    labelled(named(id, "trouble"), Role::Status, told.into())
        .flex()
        .items_center()
        .gap(layout::GAP)
        .child(
            Icon::new(IconName::TriangleAlert)
                .small()
                .flex_none()
                .text_color(theme::color(Token::StatusNeedsYou, cx)),
        )
        .child(div().min_w_0().child(told))
}

fn named(id: &SharedString, name: &str) -> SharedString {
    format!("{id}-{name}").into()
}
