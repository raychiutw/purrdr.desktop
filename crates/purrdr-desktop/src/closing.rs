use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::dialog::DialogButtonProps;
use gpui_kit::component::{Icon, IconName, Sizable as _};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, FontWeight, Pixels, Window};
use purrdr_desktop_core::{PaletteMode, Text, Token};

use crate::controls::outlined;
use crate::dialogs::OpensDialogs as _;
use crate::parts::{Words, heading, note, paw};
use crate::system::habits;
use crate::{app, layout, theme};

pub fn explain(words: Words, window: &mut Window, cx: &mut App) {
    window.show_alert(cx, move |dialog, _, cx| {
        let hides_icons = habits(cx).hides_tray_icons;
        let picture = if hides_icons { taskbar(cx) } else { top_bar() };
        let title = v_flex()
            .gap(layout::GUIDE_GAP)
            .child(picture)
            .child(heading(words.get(Text::StillRunning), layout::BASE_TEXT));
        let told = v_flex()
            .gap(layout::GAP)
            .child(note(words.get(Text::HowToQuit), cx))
            .when(hides_icons, |told| {
                told.child(note(words.get(Text::WhereTheIconIs), cx))
            });
        dialog
            .title(title)
            .description(told)
            .width(layout::NARROW_DIALOG_WIDTH)
            .p(layout::CLOSING_INSET)
            .centered()
            .button_props(DialogButtonProps::default().ok_text(words.get(Text::GotIt)))
            .on_close(|_, window, cx| app::close_main(window, cx))
    });
}

fn bar(height: Pixels) -> Div {
    h_flex()
        .w_full()
        .h(height)
        .px(layout::WIDE_GAP)
        .gap(layout::WIDE_GAP)
        .justify_end()
        .rounded(layout::CONTROL_RADIUS)
}

fn taskbar(cx: &App) -> Div {
    let ink = theme::color(Token::Ink, cx);
    let icon = h_flex()
        .h(layout::TASKBAR_ICON_HEIGHT)
        .px(layout::GAP)
        .rounded(layout::CONTROL_RADIUS)
        .bg(theme::color(Token::PressedWash, cx))
        .child(paw(layout::TRAY_PAW).text_color(ink));
    let time = v_flex()
        .items_end()
        .text_size(layout::SMALL_TEXT)
        .font_weight(FontWeight::NORMAL)
        .child("14:32")
        .child("2026/12/28");
    outlined(bar(layout::TASKBAR_HEIGHT), cx)
        .bg(theme::color(Token::SurfaceRaised, cx))
        .text_color(ink)
        .child(Icon::new(IconName::ChevronUp).small())
        .child(icon)
        .child(Icon::new(MoreIcons::Wifi).small())
        .child(Icon::new(MoreIcons::Volume1).small())
        .child(Icon::new(MoreIcons::BatteryMedium).small())
        .child(time)
}

fn top_bar() -> Div {
    let dark = |token| theme::color_in(PaletteMode::Dark, token);
    let ink = dark(Token::Ink);
    let icon = h_flex()
        .h(layout::TOP_BAR_ICON_HEIGHT)
        .px(layout::GAP)
        .rounded_full()
        .bg(dark(Token::PressedWash))
        .child(paw(layout::TRAY_PAW).text_color(ink));
    bar(layout::TOP_BAR_HEIGHT)
        .bg(dark(Token::SurfaceRaised))
        .border_1()
        .border_color(dark(Token::Separator))
        .text_color(ink)
        .child(icon)
        .child(Icon::new(MoreIcons::Wifi).small())
        .child(Icon::new(MoreIcons::Volume1).small())
        .child(Icon::new(MoreIcons::Power).small())
}
