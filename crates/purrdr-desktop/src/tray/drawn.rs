use std::sync::Arc;

use purrdr_desktop_core::{ChatKey, Color};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Resolvers, Tree};
use tray_icon::Icon;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};

use super::{TrayChoice, TrayEvents, TrayItem, TrayLook};

pub type Failure = Box<dyn std::error::Error>;

const PAW: &str = include_str!("../../assets/paw.svg");
const LEFT: f32 = 139.;
const TOP: f32 = 134.;
const SIDE: f32 = 774.;
const DOT: (f32, f32) = (758., 748.);
const DOT_RADIUS: f32 = 155.;
const GAP_RADIUS: f32 = 205.;

const OPEN: &str = "open";
const SETTINGS: &str = "settings";
const QUIT: &str = "quit";

pub struct Colors {
    pub paw: Color,
    pub dot: Color,
}

#[cfg(not(target_os = "macos"))]
impl Colors {
    pub fn on(dark: bool) -> Self {
        use purrdr_desktop_core::{Palette, PaletteMode, Token};
        let palette = Palette::new(PaletteMode::new(dark, false));
        Self {
            paw: palette.color(Token::Ink),
            dot: palette.color(Token::StatusNeedsYou),
        }
    }
}

pub fn icon(needs_you: bool, colors: &Colors, size: u32, scale: f64) -> Result<Icon, Failure> {
    let ratio = size as f32 / SIDE;
    let mut paw = Pixmap::new(size, size).ok_or("圖示大小要大於 0")?;
    let place = Transform::from_translate(-LEFT, -TOP).post_scale(ratio, ratio);
    let tree = Tree::from_str(PAW, &Options::default(), &Resolvers::default())?;
    resvg::render(&tree, place, &mut paw.as_mut());
    let (dot_x, dot_y) = ((DOT.0 - LEFT) * ratio, (DOT.1 - TOP) * ratio);
    let mut pixels = Vec::with_capacity(paw.data().len());
    for (row, line) in paw.pixels().chunks(size as usize).enumerate() {
        for (column, pixel) in line.iter().enumerate() {
            let away = (column as f32 + 0.5 - dot_x).hypot(row as f32 + 0.5 - dot_y);
            let within = |radius: f32| match needs_you {
                true => (radius * ratio - away + 0.5).clamp(0., 1.),
                false => 0.,
            };
            let dot = within(DOT_RADIUS);
            let paw = f32::from(pixel.alpha()) * (1. - within(GAP_RADIUS));
            let color = if dot > 0. { colors.dot } else { colors.paw };
            let alpha = (paw + dot * 255.).min(255.).round() as u8;
            pixels.extend([color.red, color.green, color.blue, alpha]);
        }
    }
    Ok(Icon::from_rgba_with_scale(pixels, size, size, scale)?)
}

pub fn menu(look: &TrayLook) -> Result<Menu, Failure> {
    let menu = Menu::new();
    for item in &look.items {
        match item {
            TrayItem::Heading(name) => {
                menu.append(&PredefinedMenuItem::section_header(&plain(name)))?;
            }
            TrayItem::Separator => menu.append(&PredefinedMenuItem::separator())?,
            TrayItem::Choice { name, choice } => {
                menu.append(&MenuItem::with_id(id(choice), plain(name), true, None))?;
            }
        }
    }
    Ok(menu)
}

pub fn listen(events: TrayEvents) {
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        if let Some(choice) = choice(&event.id.0) {
            events.pick(choice);
        }
    })));
}

pub fn not_shown(error: &dyn std::fmt::Display) {
    eprintln!("Purrdr could not show its tray icon / Purrdr 放不了系統匣圖示:{error}");
}

fn plain(name: &str) -> String {
    name.replace('&', "&&")
}

fn id(choice: &TrayChoice) -> String {
    match choice {
        TrayChoice::Chat(chat) => chat.to_string(),
        TrayChoice::OpenPurrdr => OPEN.to_owned(),
        TrayChoice::Settings => SETTINGS.to_owned(),
        TrayChoice::Quit => QUIT.to_owned(),
    }
}

fn choice(id: &str) -> Option<TrayChoice> {
    match id {
        OPEN => Some(TrayChoice::OpenPurrdr),
        SETTINGS => Some(TrayChoice::Settings),
        QUIT => Some(TrayChoice::Quit),
        chat => ChatKey::parse(chat).map(TrayChoice::Chat),
    }
}
