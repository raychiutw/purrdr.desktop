use gpui_kit::component::WindowExt as _;
use gpui_kit::component::dialog::{AlertDialog, Dialog, DialogId};
use gpui_kit::prelude::*;
use gpui_kit::{App, Window};
use purrdr_desktop_core::Token;

use crate::theme;

pub trait OpensDialogs {
    fn show_dialog(
        &mut self,
        cx: &mut App,
        build: impl Fn(Dialog, &mut Window, &mut App) -> Dialog + 'static,
    ) -> DialogId;

    fn show_alert(
        &mut self,
        cx: &mut App,
        build: impl Fn(AlertDialog, &mut Window, &mut App) -> AlertDialog + 'static,
    ) -> DialogId;
}

impl OpensDialogs for Window {
    fn show_dialog(
        &mut self,
        cx: &mut App,
        build: impl Fn(Dialog, &mut Window, &mut App) -> Dialog + 'static,
    ) -> DialogId {
        self.open_dialog(cx, move |dialog, window, cx| {
            build(on_card(dialog, cx), window, cx)
        })
    }

    fn show_alert(
        &mut self,
        cx: &mut App,
        build: impl Fn(AlertDialog, &mut Window, &mut App) -> AlertDialog + 'static,
    ) -> DialogId {
        self.open_alert_dialog(cx, move |dialog, window, cx| {
            build(on_card(dialog, cx), window, cx)
        })
    }
}

fn on_card<D: Styled>(dialog: D, cx: &App) -> D {
    dialog.bg(theme::color(Token::SurfaceCard, cx))
}
