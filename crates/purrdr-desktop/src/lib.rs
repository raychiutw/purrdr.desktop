mod add_host;
mod add_ssh;
mod agents_page;
mod app;
mod approval_card;
mod arrangement;
mod ask_about_notifications;
#[cfg(target_os = "linux")]
mod asked_to_quit;
mod assets;
mod backup;
mod chat_list;
mod closing;
mod commands;
mod composer;
mod connection_test;
mod connections_page;
mod controls;
mod conversation_view;
mod devices_page;
mod display_needs;
mod dock;
mod edit_connection;
mod enter_address;
mod fingerprint;
mod folder_view;
mod herdr_page;
mod host_icon;
mod host_page;
mod host_service_page;
mod host_status;
mod hosts_page;
mod install_host;
mod keys;
mod layout;
mod licenses;
mod login_item;
mod login_item_note;
mod main_window;
mod material;
mod menu;
mod new_chat_view;
mod new_device_view;
mod new_version;
mod notifications_page;
mod notifier;
mod outgoing_view;
mod parts;
mod permission_note;
mod placement;
mod platform_ime;
mod question;
mod question_card;
mod request_frame;
mod request_view;
mod settings_window;
mod system;
pub mod system_message;
mod system_panels;
mod tab_change_view;
mod terminal_paint;
mod terminal_view;
mod theme;
mod this_computer;
mod tray;
mod tray_note;
mod upkeep_parts;

pub use app::{
    Opening, composer_input, has_tray, listen_for_opening, reload_shown_host, reopen,
    request_input, start_as, terminal_view,
};
pub use arrangement::Arrangement;
#[cfg(target_os = "linux")]
pub use asked_to_quit::quit_when_asked;
pub use assets::Assets;
pub use commands::{
    COMMANDS, Chats, InFront, Now, Opens, View, WindowMenuItem, menu_bar, window_menu,
};
pub use display_needs::{DisplayNeeds, tell_display_needs};
pub use dock::{Dock, use_dock};
pub use keys::key_bindings;
pub use login_item::{LoginItem, LoginItemNews, system_login_item};
pub use menu::{Choice, Menu, has_context_menu, opens_menu, pop_up_button};
pub use notifier::{Clicks, Notifier, Permissions, Sounds, Withdrawn, system_notifier};
pub use system::System;
pub use system_panels::{MenuLine, MenuPlace, Question, SystemPanels, use_system_panels};
pub use terminal_view::TerminalView;
pub use tray::{Tray, TrayChoice, TrayEvents, TrayItem, TrayLook, TrayPresence, system_tray};
