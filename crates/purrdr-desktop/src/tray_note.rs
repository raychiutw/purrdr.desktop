use gpui_kit::component::{Icon, IconName, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div};
use purrdr_desktop_core::{Text, Token};

use crate::parts::{Words, card, heading, note};
use crate::{app, layout, theme};

pub fn tray_note(words: &Words, cx: &App) -> Option<Div> {
    app::quits_when_closed(cx).then(|| {
        let color = theme::color(Token::AccentText, cx);
        card(cx).child(
            h_flex()
                .items_start()
                .gap(layout::WIDE_GAP)
                .child(Icon::new(IconName::Info).flex_none().text_color(color))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .items_start()
                        .gap(layout::GAP)
                        .child(heading(words.get(Text::NoTray), layout::BODY_TEXT))
                        .child(note(words.get(Text::ClosingQuits), cx)),
                ),
        )
    })
}
