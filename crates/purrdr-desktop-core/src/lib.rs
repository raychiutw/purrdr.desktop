mod desktop;
mod language;
mod palette;
mod settings;
mod text;
mod window;

pub use desktop::{Action, Desktop, SIDEBAR_WIDTHS, State};
pub use language::{Language, LanguageChoice};
pub use palette::{Color, Palette, PaletteMode, Token};
pub use settings::{AppearanceChoice, SettingsPage};
pub use text::Text;
pub use window::{Area, Columns, Display, Panes, WindowPlacement};
