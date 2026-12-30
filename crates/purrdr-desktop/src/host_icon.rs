use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::Icon;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Pixels, div};
use purrdr_desktop_core::{HostIcon, Text, Token};

use crate::parts::Words;
use crate::{layout, theme};

pub fn picture(icon: HostIcon) -> Icon {
    match icon {
        HostIcon::Desktop => MoreIcons::Monitor,
        HostIcon::Laptop => MoreIcons::Laptop,
        HostIcon::MacMini => MoreIcons::HardDrive,
        HostIcon::Rack => MoreIcons::Server,
        HostIcon::Pc => MoreIcons::PcCase,
        HostIcon::Display => MoreIcons::TvMinimal,
        HostIcon::Board => MoreIcons::Cpu,
        HostIcon::Console => MoreIcons::Gamepad2,
        HostIcon::Home => MoreIcons::House,
        HostIcon::Cloud => MoreIcons::Cloud,
        HostIcon::Terminal => MoreIcons::SquareTerminal,
        HostIcon::None => MoreIcons::Ban,
    }
    .into()
}

pub fn name(icon: HostIcon, words: &Words) -> &'static str {
    let name = match icon {
        HostIcon::MacMini => return "Mac mini",
        HostIcon::Pc => return "PC",
        HostIcon::Desktop => Text::IconDesktop,
        HostIcon::Laptop => Text::IconLaptop,
        HostIcon::Rack => Text::IconRack,
        HostIcon::Display => Text::IconDisplay,
        HostIcon::Board => Text::IconBoard,
        HostIcon::Console => Text::IconConsole,
        HostIcon::Home => Text::IconHome,
        HostIcon::Cloud => Text::IconCloud,
        HostIcon::Terminal => Text::IconTerminal,
        HostIcon::None => Text::IconNone,
    };
    words.get(name)
}

pub fn badge(icon: HostIcon, size: Pixels, cx: &App) -> Div {
    match icon {
        HostIcon::None => div().flex_none().size(size),
        icon => choice(icon, size, cx),
    }
}

pub fn choice(icon: HostIcon, size: Pixels, cx: &App) -> Div {
    h_flex()
        .flex_none()
        .justify_center()
        .size(size)
        .rounded_full()
        .bg(theme::color(Token::IconWash, cx))
        .child(
            picture(icon)
                .size(size * layout::HOST_ICON_SHARE)
                .text_color(theme::color(Token::AccentText, cx)),
        )
}
