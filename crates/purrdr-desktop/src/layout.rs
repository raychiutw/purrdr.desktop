use gpui_kit::{DefiniteLength, Pixels, Point, Rems, Size, point, px, relative, rems, size};

pub const BASE_TEXT: Pixels = px(15.);
pub const WELCOME_TEXT: Pixels = px(20.);
pub const TITLE_TEXT: Pixels = px(17.);
pub const BODY_TEXT: Pixels = px(13.);

pub const TITLE_BAR_HEIGHT: Pixels = px(50.);
pub const TITLE_BAR_START: Pixels = px(8.);
pub const TITLE_BAR_START_AFTER_LIGHTS: Pixels = px(80.);
pub const TITLE_BAR_END: Pixels = px(10.);
pub const TRAFFIC_LIGHTS: Point<Pixels> = point(px(18.), px(18.));
pub const TITLE_INSET: Pixels = px(20.);
pub const CONTROL_SIZE: Pixels = px(28.);

pub const SIDEBAR_INSET: Pixels = px(8.);
pub const SIDEBAR_ROW_HEIGHT: Pixels = px(30.);
pub const SETTINGS_SIDEBAR_WIDTH: Pixels = px(192.);

pub const SMALL_TEXT: Pixels = px(11.);
pub const LAST_MESSAGE_TEXT: Pixels = px(12.);
pub const CHAT_ROW_HEIGHT: Pixels = px(66.);
pub const CHAT_ROW_GAP: Pixels = px(11.);
pub const CHAT_ROW_INSET: Pixels = px(10.);
pub const AVATAR: Pixels = px(38.);
pub const PINNED_AVATAR: Pixels = px(48.);
pub const PINNED_WIDTH: DefiniteLength = relative(1. / 3.);
pub const PINNED_INSET: Pixels = px(6.);
pub const BADGE: Pixels = px(16.);
pub const BADGE_ICON: Pixels = px(12.);
pub const BADGE_RING: Pixels = px(9.);
pub const BADGE_TEXT: Pixels = px(10.);

pub const CONVERSATION_WIDTH: Pixels = px(840.);
pub const SAID_WIDTH: DefiniteLength = relative(0.76);
pub const MESSAGE_GAP: Pixels = px(14.);
pub const PARAGRAPH_GAP: Rems = rems(0.6);
pub const BUBBLE_RADIUS: Pixels = px(16.);
pub const BUBBLE_INSET: Pixels = px(13.);
pub const BUBBLE_TOP: Pixels = px(8.);
pub const TABLE_CELL_TOP: Pixels = px(6.);
pub const STEPS_HEIGHT: Pixels = px(32.);
pub const REQUEST_WIDTH: Pixels = px(638.);
pub const REQUEST_SHARE: f32 = 0.32;
pub const REQUEST_SHARE_WITH_CHOICES: f32 = 0.22;
pub const REQUEST_SHARE_WHEN_SHORT: f32 = 0.12;
pub const REQUEST_LEAST: Pixels = px(40.);
pub const SHORT_WINDOW: Pixels = px(640.);
pub const BARELY: Pixels = px(1.);
pub const COMPOSER_RADIUS: Pixels = px(20.);
pub const COMPOSER_INSET: Pixels = px(5.);
pub const COMPOSER_BUTTON: Pixels = px(28.);
pub const COMPOSER_BUTTON_LIFT: Pixels = px(4.);
pub const STOP_SQUARE: Pixels = px(9.);
pub const DRAWN_AHEAD: Pixels = px(600.);
pub const PAGE_OVERLAP: Pixels = px(40.);

pub const TERMINAL_TEXT: Pixels = px(13.);
pub const TERMINAL_LINE: f32 = 1.2;
pub const TERMINAL_INSET: Pixels = px(18.);
pub const TERMINAL_BAR_HEIGHT: Pixels = px(44.);

pub const PAGE_INSET: Pixels = px(24.);
pub const CARD_INSET: Pixels = px(14.);
pub const CARD_RADIUS: Pixels = px(10.);
pub const KIND_INSET: Pixels = px(27.);
pub const DISABLED_ICON: f32 = 0.5;
pub const CONTROL_RADIUS: Pixels = px(6.);
pub const EMPTY_PAGE_WIDTH: Pixels = px(420.);
pub const GUIDE_WIDTH: Pixels = px(460.);
pub const GUIDE_GAP: Pixels = px(16.);
pub const COMMAND_INSET: Pixels = px(6.);
pub const STEP_SIZE: Pixels = px(22.);
pub const OUTCOME_ICON: Pixels = px(36.);
pub const DIGIT_WIDTH: Pixels = px(46.);
pub const DIGIT_HEIGHT: Pixels = px(58.);
pub const DIGIT_TEXT: Pixels = px(28.);
pub const DIGIT_GROUP_GAP: Pixels = px(20.);
pub const DIALOG_WIDTH: Pixels = px(360.);
pub const CLOSING_WIDTH: Pixels = px(380.);
pub const CLOSING_INSET: Pixels = px(22.);
pub const TASKBAR_HEIGHT: Pixels = px(48.);
pub const TASKBAR_ICON_HEIGHT: Pixels = px(38.);
pub const TOP_BAR_HEIGHT: Pixels = px(32.);
pub const TOP_BAR_ICON_HEIGHT: Pixels = px(26.);
pub const TRAY_PAW: Pixels = px(18.);
pub const WELCOME_PAW: Pixels = px(104.);
pub const ABOUT_PAW: Pixels = px(88.);
pub const LANGUAGE_MENU_WIDTH: Pixels = px(180.);
pub const PREVIEW_HEIGHT: Pixels = px(78.);
pub const PREVIEW_SIDEBAR: DefiniteLength = relative(0.31);
pub const PREVIEW_BAR_HEIGHT: Pixels = px(8.);
pub const PREVIEW_LINE_HEIGHT: Pixels = px(5.);

pub const TIGHT_GAP: Pixels = px(2.);
pub const GAP: Pixels = px(8.);
pub const WIDE_GAP: Pixels = px(12.);

pub const SETTINGS_WINDOW: Size<Pixels> = size(px(720.), px(460.));
