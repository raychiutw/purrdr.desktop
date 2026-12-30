use gpui_kit::component::IconName;
use gpui_kit::{App, Div};
use purrdr_desktop_core::{Text, Token};

use crate::parts::{Words, explained};
use crate::{app, theme};

pub fn tray_note(words: &Words, cx: &App) -> Option<Div> {
    app::quits_when_closed(cx).then(|| {
        let color = theme::color(Token::AccentText, cx);
        let (title, told) = (words.get(Text::NoTray), words.get(Text::ClosingQuits));
        explained(IconName::Info, color, title, told, None, words, cx)
    })
}
