use gpui_kit::component::{Theme, ThemeColor, ThemeMode};
use gpui_kit::{App, Global, Hsla, Rgba, WindowAppearance, transparent_black};
use purrdr_desktop_core::{AppearanceChoice, Palette, PaletteMode, Token};

use crate::display_needs::{DisplayNeeds, display_needs};
use crate::layout;
use crate::system::habits;

const BEHIND_DIALOG: f32 = 0.22;
const DANGER_HOVERED: f32 = 0.6;
const DANGER_PRESSED: f32 = 0.2;

struct CurrentPalette(Palette, DisplayNeeds);

impl Global for CurrentPalette {}

pub fn color(token: Token, cx: &App) -> Hsla {
    hsla(cx.global::<CurrentPalette>().0, token)
}

pub fn needs(cx: &App) -> DisplayNeeds {
    cx.global::<CurrentPalette>().1
}

pub fn palette(cx: &App) -> Palette {
    cx.global::<CurrentPalette>().0
}

pub fn color_in(mode: PaletteMode, token: Token) -> Hsla {
    hsla(Palette::new(mode), token)
}

pub fn apply(choice: AppearanceChoice, cx: &mut App) {
    let chosen = match choice {
        AppearanceChoice::System => None,
        AppearanceChoice::Light => Some(WindowAppearance::Light),
        AppearanceChoice::Dark => Some(WindowAppearance::Dark),
    };
    cx.set_window_appearance(chosen);
    refresh(choice, cx);
}

pub fn refresh(choice: AppearanceChoice, cx: &mut App) {
    let dark = match choice {
        AppearanceChoice::System => matches!(
            cx.window_appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        ),
        AppearanceChoice::Light => false,
        AppearanceChoice::Dark => true,
    };
    let needs = display_needs(cx);
    let palette = Palette::new(PaletteMode::new(dark, needs.more_contrast));
    cx.set_global(CurrentPalette(palette, needs));
    let mac_look = habits(cx).mac_look;
    let mode = if dark {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    Theme::change(mode, None, cx);
    let card_radius = habits(cx).card_radius;
    Theme::update(cx, |theme| {
        theme.font_size = layout::BASE_TEXT;
        theme.radius = layout::CONTROL_RADIUS;
        theme.radius_lg = card_radius;
        paint(&mut theme.colors, palette);
        paint_plain_buttons(&mut theme.colors, palette);
        theme.colors.overlay = hsla(palette, palette.shade()).opacity(BEHIND_DIALOG);
        if mac_look {
            theme.colors.group_box = hsla(palette, Token::SurfaceRaised);
        }
    });
}

fn hsla(palette: Palette, token: Token) -> Hsla {
    let color = palette.color(token);
    Rgba {
        r: f32::from(color.red) / 255.,
        g: f32::from(color.green) / 255.,
        b: f32::from(color.blue) / 255.,
        a: color.opacity,
    }
    .into()
}

fn paint_plain_buttons(theme: &mut ThemeColor, palette: Palette) {
    let fill = hsla(palette, palette.plain_button());
    let wash = hsla(palette, Token::PressedWash);
    theme.button_secondary = fill;
    theme.button_secondary_hover = fill.blend(wash);
    theme.button_secondary_active = fill.blend(wash).blend(wash);
    theme.button_danger = fill;
    theme.button_danger_hover = fill.opacity(DANGER_HOVERED);
    theme.button_danger_active = fill.opacity(DANGER_PRESSED);
    theme.button_danger_foreground = hsla(palette, Token::Destructive);
}

pub fn round_fill(is_ready: bool, cx: &App) -> Token {
    if is_ready {
        palette(cx).plain_button()
    } else {
        Token::DisabledFill
    }
}

macro_rules! paint {
    ($theme:ident, $($color:expr => $($field:ident)+;)*) => {
        $($($theme.$field = $color;)+)*
    };
}

fn paint(theme: &mut ThemeColor, palette: Palette) {
    let of = |token| hsla(palette, token);
    paint! { theme,
        transparent_black() => scrollbar table_even list_even tab tab_bar title_bar_border;
        of(Token::SurfaceChat) => background accordion list table title_bar status_bar;
        of(Token::SurfaceCard) => group_box tab_active button;
        of(Token::OnFill) => switch_thumb slider_thumb;
        of(Token::QuoteBar) => switch;
        of(Token::SurfaceField) => muted secondary skeleton tab_bar_segmented
            description_list_label list_head table_head table_foot;
        of(Token::SurfaceRaised) => popover;
        of(Token::SurfaceList) => sidebar;
        of(Token::SurfaceSelected) => sidebar_accent;
        of(Token::PressedWash) => accent list_hover list_active table_hover table_active
            secondary_hover secondary_active button_hover button_active;
        of(Token::Separator) => border input drag_border sidebar_border status_bar_border
            table_row_border window_border chart_grid;
        of(Token::Ink) => foreground accent_foreground button_foreground
            button_secondary_foreground group_box_foreground popover_foreground
            secondary_foreground sidebar_foreground sidebar_accent_foreground tab_foreground
            tab_active_foreground description_list_label_foreground table_head_foreground
            table_foot_foreground;
        of(Token::InkSecondary) => muted_foreground scrollbar_thumb scrollbar_thumb_hover;
        of(Token::Accent) => primary primary_hover primary_active button_primary
            button_primary_hover button_primary_active sidebar_primary progress_bar slider_bar
            caret;
        of(Token::OnAccent) => primary_foreground button_primary_foreground
            sidebar_primary_foreground;
        of(Token::AccentText) => ring link link_hover link_active list_active_border
            table_active_border list_highlight_foreground;
        of(Token::AccentWash) => selection drop_target;
        of(Token::Destructive) => danger danger_hover danger_active chart_bearish red red_light
            magenta magenta_light;
        of(Token::StatusNeedsYou) => warning warning_hover warning_active button_warning
            button_warning_hover button_warning_active yellow yellow_light chart_4;
        of(Token::StatusWorking) => success success_hover success_active button_success
            button_success_hover button_success_active chart_bullish chart_1 green green_light
            cyan cyan_light;
        of(Token::StatusIdle) => info info_hover info_active button_info button_info_hover
            button_info_active chart_2 chart_3 chart_5 blue blue_light;
        of(Token::Page) => danger_foreground warning_foreground
            button_warning_foreground success_foreground button_success_foreground
            info_foreground button_info_foreground;
    }
}
