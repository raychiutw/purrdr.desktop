use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::popover::Popover;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Selectable as _, Sizable as _, h_flex,
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    Anchor, AnyElement, App, ClickEvent, Context, Div, DragMoveEvent, Entity, ExternalPaths,
    FontWeight, MouseButton, Pixels, Role, SharedString, Window, anchored, deferred, div,
    uniform_list,
};
use jiff::ZonedDateTime;
use purrdr_desktop_core::{
    Action, AllowedFolder, FileChange, FileItem, FileOrder, FileSelect, FileSort, FilesAct,
    FilesQuestion, FilesTrouble, FilesWindow, HostPart, Text, Token, TransferStatus,
    told_file_size, told_file_time,
};

use crate::commands::{
    CopyFilePath, CopyFiles, DeleteFiles, DownloadFiles, Find, MoveFiles, NewFolder, OpenFile,
    QuickLookSelected, RenameFile, SearchFiles, UploadFiles,
};
use crate::controls::{ButtonLook as _, capsule, round_button, tool_group};
use crate::files_parts::{act, done, icon_of, items, on_this_system, said, why};
use crate::files_window::{CONTEXT, Dropping, FilesWindowView, NAMING, WINDOW};
use crate::folder_view;
use crate::host_status::trouble_mark;
use crate::menu::{Choice, Menu, has_context_menu, opens_menu, pop_up_button};
use crate::parts::{
    Words, heading, labelled, note, over_the_top, sidebar, text_button, title_bar, title_bar_button,
};
use crate::system::{System, habits, running};
use crate::{app, assets, drag_out, layout, theme, transfers_view, work_windows};

type View = FilesWindowView;

pub fn window(
    view: &View,
    shown: &FilesWindow,
    words: &Words,
    window: &mut Window,
    cx: &mut Context<View>,
) -> AnyElement {
    let frame = div()
        .relative()
        .size_full()
        .key_context(WINDOW)
        .on_action(cx.listener(|view, _: &SearchFiles, window, cx| view.find(window, cx)))
        .on_action(cx.listener(|view, _: &Find, window, cx| view.find(window, cx)))
        .bg(cx.theme().background)
        .text_size(layout::BODY_TEXT);
    let close = |_: &ClickEvent, window: &mut Window, cx: &mut App| {
        work_windows::close(window, cx);
    };
    if !shown.is_allowed {
        let name = words.get(Text::FileManagement).into();
        let title = two_lines(name, shown.host_name.clone().into(), cx);
        return frame
            .child(consent(shown, words, cx))
            .child(over_the_top(title_bar(title, cx).on_close_window(close)))
            .into_any_element();
    }
    let width = window.viewport_size().width;
    let has_sidebar = width >= layout::FILES_WITH_SIDEBAR;
    if !has_sidebar && view.sidebar.contains_focused(window, cx) {
        let list = view.list.clone();
        window.defer(cx, move |window, cx| list.focus(window, cx));
    }
    let folders = has_sidebar.then(|| {
        let folders = folders(shown, words, window, cx);
        folders.track_focus(&view.sidebar)
    });
    let files = v_flex()
        .flex_1()
        .min_w_0()
        .h_full()
        .children(banners(view, shown, words, cx))
        .child(files(view, shown, words, window, cx));
    if habits(cx).mac_look {
        let files = files
            .pt(habits(cx).title_bar_height)
            .child(path_bar(shown, words, folders.is_none(), cx))
            .child(status(view, shown, words, cx).justify_center());
        return frame
            .child(
                h_flex()
                    .size_full()
                    .items_stretch()
                    .children(folders)
                    .child(files),
            )
            .child(over_the_top(
                title_bar(mac_tools(view, shown, words, width, cx), cx).on_close_window(close),
            ))
            .into_any_element();
    }
    let tools = v_flex()
        .flex_none()
        .w_full()
        .gap(layout::GAP)
        .px(layout::WIDE_GAP)
        .pb(layout::GAP)
        .border_b_1()
        .border_color(cx.theme().border)
        .child(places(view, shown, words, width, cx))
        .child(wide_tools(view, shown, words, cx));
    frame
        .child(
            v_flex()
                .size_full()
                .pt(habits(cx).title_bar_height)
                .child(tools)
                .child(
                    h_flex()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .items_stretch()
                        .children(folders)
                        .child(files),
                )
                .child(status(view, shown, words, cx)),
        )
        .child(over_the_top(
            title_bar(plain_title(shown, words, cx), cx).on_close_window(close),
        ))
        .into_any_element()
}

fn plain_title(shown: &FilesWindow, words: &Words, cx: &App) -> Div {
    let title = words.about(Text::FilesOnHost, &shown.host_name);
    two_lines(title.into(), words.get(connection(shown)).into(), cx)
}

fn two_lines(title: SharedString, told: SharedString, cx: &App) -> Div {
    h_flex().flex_1().min_w_0().pl(layout::GAP).child(
        v_flex()
            .flex_1()
            .min_w_0()
            .child(
                labelled("files-title", Role::Heading, title.clone())
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                div()
                    .text_size(layout::SMALL_TEXT)
                    .text_color(cx.theme().muted_foreground)
                    .child(told),
            ),
    )
}

fn connection(shown: &FilesWindow) -> Text {
    match (shown.is_reached, shown.is_read_only) {
        (true, true) => Text::ConnectedReadOnly,
        (true, false) => Text::Connected,
        (false, _) => Text::Offline,
    }
}

fn consent(shown: &FilesWindow, words: &Words, cx: &Context<View>) -> AnyElement {
    let accent = theme::color(Token::AccentText, cx);
    let point = |icon: Icon, text| {
        h_flex()
            .w_full()
            .gap(layout::GAP)
            .child(icon.small().flex_none().text_color(accent))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(said(words.copying(text, cx), Role::ListItem)),
            )
    };
    let folders = shown.allowed.folders.iter();
    let folders: Vec<_> = folders.map(|folder| folder.shown.clone()).collect();
    let host = shown.host.clone();
    let listed = (!folders.is_empty()).then(|| {
        v_flex()
            .w_full()
            .gap(layout::TIGHT_GAP)
            .p(layout::WIDE_GAP)
            .rounded(habits(cx).card_radius)
            .bg(cx.theme().group_box)
            .child(heading(words.get(Text::MayManageThese), layout::BODY_TEXT))
            .children(folders.into_iter().map(|folder| {
                div()
                    .font_family(cx.theme().mono_font_family.clone())
                    .child(said(folder, Role::Label))
            }))
    });
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .px(layout::PAGE_INSET)
        .pt(habits(cx).title_bar_height)
        .child(
            v_flex()
                .w_full()
                .max_w(layout::GUIDE_WIDTH)
                .gap(layout::GUIDE_GAP)
                .child(
                    v_flex()
                        .w_full()
                        .items_center()
                        .text_center()
                        .gap(layout::GAP)
                        .child(
                            Icon::new(IconName::Folder)
                                .size(layout::CONSENT_ICON)
                                .text_color(accent),
                        )
                        .child(heading(words.get(Text::FilesNotOnYet), layout::TITLE_TEXT))
                        .child(note(
                            &words.about(Text::FilesNotOnYetTold, &shown.host_name),
                            cx,
                        )),
                )
                .child(
                    v_flex()
                        .w_full()
                        .gap(layout::GAP)
                        .child(point(Icon::new(IconName::Folder), Text::FilesMayBrowse))
                        .child(point(
                            Icon::new(MoreIcons::Download),
                            Text::FilesMayTransfer,
                        ))
                        .child(point(Icon::new(MoreIcons::Pencil), Text::FilesMayChange)),
                )
                .children(listed)
                .child(note(words.get(Text::PrivateAndLater), cx))
                .child(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap(layout::GAP)
                        .child(
                            Button::new("files-later")
                                .plain(cx)
                                .label(words.get(Text::NotNow))
                                .on_click(|_, window, cx| work_windows::close(window, cx)),
                        )
                        .child(
                            Button::new("allow-files")
                                .main(cx)
                                .label(words.get(Text::TurnOnFiles))
                                .on_click(move |_, _, cx| act(&host, FilesAct::Allow, cx)),
                        ),
                ),
        )
        .into_any_element()
}

fn folders(shown: &FilesWindow, words: &Words, window: &mut Window, cx: &mut Context<View>) -> Div {
    let mac_look = habits(cx).mac_look;
    let is_active = window.is_window_active();
    let root = shown.trail.first().map(|folder| folder.path.clone());
    let rows = shown
        .allowed
        .folders
        .iter()
        .enumerate()
        .map(|(place, folder)| {
            let is_here = root.as_ref() == Some(&folder.path);
            let name = SharedString::from(folder_view::name(&folder.name, words).to_owned());
            let (fill, text, icon) = match (is_here, is_active) {
                (true, true) => {
                    let text = theme::color(Token::OnFill, cx);
                    (Some(theme::color(Token::SelectedFill, cx)), text, text)
                }
                (is_here, _) => (
                    is_here.then_some(cx.theme().sidebar_accent),
                    cx.theme().foreground,
                    theme::color(Token::AccentText, cx),
                ),
            };
            let (host, path) = (shown.host.clone(), folder.path.clone());
            Button::new(("allowed-folder", place))
                .ghost()
                .w_full()
                .h(layout::SIDEBAR_ROW_HEIGHT)
                .rounded(layout::CONTROL_RADIUS)
                .accessibility_label(name.clone())
                .selected(is_here)
                .text_color(text)
                .when_some(fill, |row, fill| row.bg(fill))
                .child(
                    h_flex()
                        .w_full()
                        .min_w_0()
                        .gap(layout::GAP)
                        .when(is_here, |row| row.font_weight(FontWeight::SEMIBOLD))
                        .child(Icon::new(IconName::Folder).flex_none().text_color(icon))
                        .child(div().min_w_0().truncate().child(name)),
                )
                .on_click(move |_, _, cx| act(&host, FilesAct::Go(path.clone()), cx))
        });
    let host = shown.host.clone();
    let help = text_button(
        "cannot-find-folder",
        theme::color(Token::AccentText, cx),
        cx,
    )
    .label(words.get(Text::CannotFindFolder))
    .on_click(move |_, _, cx| see_allowed_folders(&host, cx));
    let dot = if shown.is_reached {
        theme::color(Token::AccentText, cx)
    } else {
        cx.theme().muted_foreground
    };
    let host = v_flex()
        .flex_none()
        .px(layout::GAP)
        .pb(layout::GAP)
        .child(
            div()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .child(shown.host_name.clone()),
        )
        .child(
            h_flex()
                .gap(layout::TAG_GAP)
                .child(
                    div()
                        .flex_none()
                        .size(layout::STATUS_DOT)
                        .rounded_full()
                        .bg(dot),
                )
                .child(said(words.get(connection(shown)), Role::Status)),
        );
    let rows: Vec<_> = rows.collect();
    let shown = if mac_look {
        sidebar(window, cx)
    } else {
        v_flex().h_full().bg(cx.theme().sidebar)
    };
    shown
        .flex_none()
        .w(layout::FILES_SIDEBAR_WIDTH)
        .px(layout::SIDEBAR_INSET)
        .border_r_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .px(layout::GAP)
                .py(layout::GAP)
                .text_size(layout::SMALL_TEXT)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(cx.theme().muted_foreground)
                .child(said(words.get(Text::AllowedFoldersHeading), Role::Heading)),
        )
        .child(
            v_flex()
                .id("allowed-folders")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .children(rows)
                .child(h_flex().pt(layout::GAP).child(help)),
        )
        .child(host)
}

pub fn see_allowed_folders(host: &purrdr_desktop_core::HostId, cx: &mut App) {
    app::show_host_part(host.clone(), HostPart::Files, cx);
}

fn tool(
    id: &'static str,
    icon: impl Into<Icon>,
    name: &'static str,
    action: impl Fn(&mut View, &mut Window, &mut Context<View>) + 'static,
    cx: &Context<View>,
) -> Button {
    title_bar_button(id, icon, name, cx)
        .tooltip(name)
        .on_click(cx.listener(move |view, _, window, cx| action(view, window, cx)))
}

fn search_field(view: &View, words: &Words, cx: &App) -> Input {
    let quiet = cx.theme().muted_foreground;
    Input::new(&view.search)
        .id("search-files")
        .aria_label(words.get(Text::SearchFolder))
        .cleanable(true)
        .prefix(Icon::new(IconName::Search).text_color(quiet))
}

fn has_search(view: &View, shown: &FilesWindow, width: Pixels) -> bool {
    width >= layout::FILES_WITH_SEARCH || view.shows_search || !shown.search.is_empty()
}

fn show_search(words: &Words, cx: &Context<View>) -> Button {
    let name = words.get(Text::SearchFolder);
    tool("show-file-search", IconName::Search, name, View::find, cx)
}

fn mac_tools(
    view: &View,
    shown: &FilesWindow,
    words: &Words,
    width: Pixels,
    cx: &Context<View>,
) -> Div {
    let start = match width >= layout::FILES_WITH_SIDEBAR {
        true => layout::FILES_SIDEBAR_WIDTH - habits(cx).title_bar_start + layout::WIDE_GAP,
        false => layout::GAP,
    };
    let search = if has_search(view, shown, width) {
        div()
            .flex_none()
            .w(layout::FILES_SEARCH_WIDTH)
            .child(capsule(search_field(view, words, cx), cx).h(layout::SEARCH_HEIGHT))
            .into_any_element()
    } else {
        round_button(show_search(words, cx), false, cx)
            .size(layout::SEARCH_HEIGHT)
            .into_any_element()
    };
    let back = tool(
        "files-back",
        IconName::ChevronLeft,
        words.get(Text::Back),
        View::back,
        cx,
    );
    let forward = tool(
        "files-forward",
        IconName::ChevronRight,
        words.get(Text::GoForward),
        View::forward,
        cx,
    );
    let folder = shown.trail.last();
    let folder = folder.map(|folder| folder_view::name(&folder.name, words));
    let folder = SharedString::from(folder.unwrap_or(&shown.host_name).to_owned());
    let changes = tool_group(
        [
            tool(
                "new-folder",
                MoreIcons::FolderPlus,
                words.get(Text::NewFolder),
                View::new_folder,
                cx,
            )
            .disabled(!shown.can_change()),
            tool(
                "upload-files",
                MoreIcons::Upload,
                words.get(Text::UploadShort).trim_end_matches('…'),
                View::upload,
                cx,
            )
            .disabled(!shown.can_upload()),
        ],
        cx,
    );
    let round = |button: Button| button.size(layout::SEARCH_HEIGHT);
    h_flex()
        .w_full()
        .min_w_0()
        .gap(layout::GAP)
        .pl(start)
        .pr(layout::WIDE_GAP)
        .child(round(round_button(back, false, cx)).disabled(!shown.can_go_back))
        .child(forward.disabled(!shown.can_go_forward))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    labelled("files-title", Role::Heading, folder.clone())
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(folder),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(layout::SMALL_TEXT)
                        .text_color(cx.theme().muted_foreground)
                        .child(shown.host_name.clone()),
                ),
        )
        .child(changes)
        .child(sort_button(words, cx))
        .children(transfers(view, shown, words, cx))
        .child(search)
}

fn places(
    view: &View,
    shown: &FilesWindow,
    words: &Words,
    width: Pixels,
    cx: &Context<View>,
) -> Div {
    let button =
        |id, icon, name, action: fn(&mut View, &mut Window, &mut Context<View>), can: bool| {
            tool(id, icon, words.get(name), action, cx).disabled(!can)
        };
    h_flex()
        .w_full()
        .gap(layout::GAP)
        .child(button(
            "files-back",
            IconName::ChevronLeft,
            Text::Back,
            View::back,
            shown.can_go_back,
        ))
        .child(button(
            "files-forward",
            IconName::ChevronRight,
            Text::GoForward,
            View::forward,
            shown.can_go_forward,
        ))
        .child(button(
            "files-up",
            IconName::ArrowUp,
            Text::UpFolder,
            View::up,
            shown.can_go_up,
        ))
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .h(layout::SEARCH_HEIGHT)
                .px(layout::GAP)
                .rounded(layout::CONTROL_RADIUS)
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().secondary)
                .child(trail(shown, false, words, cx)),
        )
        .children(
            (width < layout::FILES_WITH_SIDEBAR)
                .then(|| switch_folder(shown, words, cx))
                .flatten(),
        )
        .child(match has_search(view, shown, width) {
            true => div()
                .flex_none()
                .w(layout::FILES_SEARCH_WIDTH)
                .child(search_field(view, words, cx))
                .into_any_element(),
            false => show_search(words, cx).into_any_element(),
        })
}

fn wide_tools(view: &View, shown: &FilesWindow, words: &Words, cx: &Context<View>) -> Div {
    let button =
        |id, icon, name, action: fn(&mut View, &mut Window, &mut Context<View>), can: bool| {
            Button::new(id)
                .ghost()
                .small()
                .icon(Icon::new(icon))
                .label(words.asking(name, cx))
                .disabled(!can)
                .on_click(cx.listener(move |view, _, window, cx| action(view, window, cx)))
        };
    h_flex()
        .w_full()
        .gap(layout::GAP)
        .child(button(
            "new-folder",
            MoreIcons::FolderPlus,
            Text::NewFolder,
            View::new_folder,
            shown.can_change(),
        ))
        .child(button(
            "upload-files",
            MoreIcons::Upload,
            Text::UploadShort,
            View::upload,
            shown.can_upload(),
        ))
        .child(button(
            "download-files",
            MoreIcons::Download,
            Text::DownloadEllipsis,
            View::download,
            shown.can_download(),
        ))
        .child(div().flex_1())
        .child(sort_button(words, cx))
        .children(transfers(view, shown, words, cx))
}

fn transfers(
    view: &View,
    shown: &FilesWindow,
    words: &Words,
    cx: &Context<View>,
) -> Option<AnyElement> {
    if shown.transfers.is_empty() {
        return None;
    }
    let share = transfers_view::share_done(&shown.transfers);
    let has_failed = shown.transfers.iter().any(|kept| kept.has_failed());
    let color = if has_failed {
        cx.theme().danger
    } else {
        cx.theme().foreground
    };
    let name = words.get(Text::Transfers);
    let label = match shown.active_transfers() {
        0 => name.to_owned(),
        1 => words.get(Text::OneTransferUnderWay).to_owned(),
        count => words.counted(Text::TransfersUnderWay, count),
    };
    let button = Button::new("transfers")
        .accessibility_label(label)
        .tooltip(name)
        .child(
            v_flex()
                .items_center()
                .gap(layout::TIGHT_GAP)
                .child(
                    Icon::new(MoreIcons::CircleArrowDown)
                        .small()
                        .text_color(color),
                )
                .children(share.map(|share| {
                    Progress::new("transfers-bar")
                        .value(share)
                        .accessibility_label(name)
                        .w(layout::SMALL_PROGRESS_WIDTH)
                        .h(layout::SMALL_PROGRESS)
                })),
        );
    let entity = cx.entity();
    let opens = entity.clone();
    let words = *words;
    let popover = Popover::new("transfers-list")
        .anchor(Anchor::TopRight)
        .open(view.shows_transfers)
        .on_open_change(move |is_open, _, cx| {
            opens.update(cx, |view, cx| {
                view.shows_transfers = *is_open;
                cx.notify();
            });
        })
        .trigger(round_button(button, false, cx))
        .content(move |_, _, cx| {
            let shown = entity.read(cx).shown(cx);
            div()
                .id("transfers-shown")
                .max_h(layout::TRANSFERS_HEIGHT)
                .overflow_y_scroll()
                .children(shown.map(|shown| transfers_view::list(&shown, &words, cx)))
        });
    Some(popover.into_any_element())
}

pub fn directions(by: FileOrder) -> [(bool, Text); 2] {
    match by {
        FileOrder::Name => [(false, Text::AToZ), (true, Text::ZToA)],
        FileOrder::Modified => [(true, Text::NewestFirst), (false, Text::OldestFirst)],
        FileOrder::Size => [(true, Text::LargestFirst), (false, Text::SmallestFirst)],
    }
}

pub const ORDERS: [(FileOrder, Text); 3] = [
    (FileOrder::Name, Text::FileName),
    (FileOrder::Modified, Text::FileDateModified),
    (FileOrder::Size, Text::FileSize),
];

fn sort_menu(shown: &FilesWindow, words: &Words) -> Menu {
    let choice = |name, sort: FileSort| {
        let host = shown.host.clone();
        Choice::new(words.get(name)).on_choose(move |_, cx| {
            act(&host, FilesAct::Sort(sort), cx);
        })
    };
    let now = shown.sort;
    let menu = ORDERS.into_iter().fold(Menu::new(), |menu, (by, name)| {
        menu.choice(choice(name, FileSort::by(by)).checked(now.by == by))
    });
    let directions = directions(now.by).into_iter();
    directions.fold(menu.separator(), |menu, (descending, name)| {
        let sort = FileSort { descending, ..now };
        menu.choice(choice(name, sort).checked(now.descending == descending))
    })
}

fn sort_button(words: &Words, cx: &Context<View>) -> AnyElement {
    let name = words.get(Text::SortFiles);
    let icon = Icon::empty().path(assets::FILTER);
    let button = Button::new("sort-files")
        .icon(icon)
        .accessibility_label(name);
    let button = if habits(cx).mac_look {
        round_button(button.tooltip(name), false, cx)
    } else {
        button.ghost().small().label(name)
    };
    let (view, words) = (cx.entity(), *words);
    opens_menu(
        button,
        Anchor::TopRight,
        move |_, cx| {
            let shown = view.read(cx).shown(cx);
            shown.map_or_else(Menu::new, |shown| sort_menu(&shown, &words))
        },
        cx,
    )
}

fn trail(
    shown: &FilesWindow,
    has_icons: bool,
    words: &Words,
    cx: &Context<View>,
) -> impl IntoElement + use<> {
    let last = shown.trail.len().saturating_sub(1);
    let quiet = cx.theme().muted_foreground;
    let accent = theme::color(Token::AccentText, cx);
    let names = shown
        .trail
        .iter()
        .map(|folder| folder_view::name(&folder.name, words));
    let label: Vec<_> = [shown.host_name.as_str()]
        .into_iter()
        .chain(names)
        .collect();
    let steps = shown.trail.iter().enumerate().map(|(place, folder)| {
        let name = SharedString::from(folder_view::name(&folder.name, words).to_owned());
        let (host, path) = (shown.host.clone(), folder.path.clone());
        let is_last = place == last;
        h_flex()
            .min_w_0()
            .gap(layout::TAG_GAP)
            .child(
                Icon::new(IconName::ChevronRight)
                    .xsmall()
                    .flex_none()
                    .text_color(quiet),
            )
            .when(has_icons, |step| {
                step.child(
                    Icon::new(IconName::Folder)
                        .small()
                        .flex_none()
                        .text_color(accent),
                )
            })
            .child(
                div()
                    .id(("files-step", place))
                    .role(Role::Link)
                    .aria_label(name.clone())
                    .test_support()
                    .min_w_0()
                    .truncate()
                    .text_color(if is_last {
                        cx.theme().foreground
                    } else {
                        quiet
                    })
                    .when(is_last && !has_icons, |step| {
                        step.font_weight(FontWeight::SEMIBOLD)
                    })
                    .child(name)
                    .on_click(move |_, _, cx| act(&host, FilesAct::Go(path.clone()), cx)),
            )
    });
    labelled(
        "files-trail",
        Role::Navigation,
        format!("{}: {}", words.get(Text::FilePath), label.join(" › ")).into(),
    )
    .flex()
    .items_center()
    .min_w_0()
    .gap(layout::TAG_GAP)
    .child(
        Icon::new(MoreIcons::Monitor)
            .small()
            .flex_none()
            .text_color(quiet),
    )
    .child(
        div()
            .flex_none()
            .text_color(quiet)
            .child(shown.host_name.clone()),
    )
    .children(steps)
}

fn switch_folder(shown: &FilesWindow, words: &Words, cx: &App) -> Option<AnyElement> {
    let folders = &shown.allowed.folders;
    let here = shown.trail.first().map(|folder| folder.path.clone());
    let named = |folder: &AllowedFolder| folder_view::name(&folder.name, words).to_owned();
    let is_here = |path: &str| here.as_deref() == Some(path);
    let current = folders.iter().find(|folder| is_here(&folder.path))?;
    let choices: Vec<_> = folders
        .iter()
        .map(|folder| (folder.path.clone(), named(folder), is_here(&folder.path)))
        .collect();
    let host = shown.host.clone();
    let menu = move |_: &mut Window, _: &mut App| {
        choices
            .iter()
            .fold(Menu::new(), |menu, (path, name, is_here)| {
                let (host, path) = (host.clone(), path.clone());
                let choice = Choice::new(name.clone()).checked(*is_here);
                menu.choice(
                    choice.on_choose(move |_, cx| act(&host, FilesAct::Go(path.clone()), cx)),
                )
            })
    };
    let name = named(current);
    let label = format!("{}: {name}", words.get(Text::AllowedFoldersHeading));
    (folders.len() > 1)
        .then(|| pop_up_button("switch-allowed-folder", label, name, false, menu, cx))
}

fn path_bar(shown: &FilesWindow, words: &Words, is_narrow: bool, cx: &Context<View>) -> Div {
    h_flex()
        .flex_none()
        .w_full()
        .h(layout::FILES_BAR_HEIGHT)
        .px(layout::TERMINAL_INSET)
        .border_t_1()
        .border_color(cx.theme().border)
        .text_size(layout::LAST_MESSAGE_TEXT)
        .gap(layout::GAP)
        .children(is_narrow.then(|| switch_folder(shown, words, cx)).flatten())
        .child(trail(shown, true, words, cx))
}

fn counted(shown: &FilesWindow, words: &Words, cx: &App) -> String {
    let count = shown.items.len();
    if !shown.search.is_empty() {
        let found = match count {
            1 => words.get(Text::OneItemFound).to_owned(),
            count => words.counted(Text::ManyItemsFound, count),
        };
        let folder = shown.trail.last();
        let folder = folder.map(|folder| folder_view::name(&folder.name, words));
        let only = words.about(Text::OnlySearchingIn, folder.unwrap_or_default());
        return format!("{found} · {only}");
    }
    let selected = shown.selected_items();
    if selected.is_empty() {
        return items(count, words);
    }
    let told = words.about(Text::ItemsSelected, &selected.len().to_string());
    let told = told.replace("{count}", &count.to_string());
    let sizes: Option<u64> = selected.iter().map(|item| item.size).sum();
    match sizes.filter(|_| running(cx) != System::Mac) {
        Some(sizes) => format!("{told} · {}", told_file_size(sizes)),
        None => told,
    }
}

fn under_way(shown: &FilesWindow, words: &Words, cx: &App) -> Option<String> {
    let under_way = shown.under_way.as_ref()?;
    let (one, into) = match under_way.change {
        FileChange::Move => (Text::MovingItems, Some(Text::MovingItemsTo)),
        FileChange::Copy => (Text::CopyingItems, Some(Text::CopyingItemsTo)),
        FileChange::Delete => (Text::DeletingItems, None),
        _ => (Text::ChangingItems, None),
    };
    let told = match (into, &under_way.into) {
        (Some(told), Some(folder)) => words.copying(told, cx).replace("{name}", folder),
        _ => words.copying(one, cx),
    };
    Some(told.replace("{count}", &under_way.count.to_string()))
}

fn what_was_done(shown: &FilesWindow, words: &Words, cx: &App) -> Option<Div> {
    let outcome = shown.outcome.as_ref()?;
    let handled = outcome.replaced + outcome.kept_both + outcome.skipped;
    if !outcome.not_done.is_empty() || handled == 0 {
        return None;
    }
    let told = words.get(Text::SameNamesHandled);
    let told = told
        .replace("{replaced}", &outcome.replaced.to_string())
        .replace("{kept}", &outcome.kept_both.to_string())
        .replace("{skipped}", &outcome.skipped.to_string());
    let finished = (outcome.done > 0).then(|| {
        let title = words.about(Text::FinishedThese, &items(outcome.done, words));
        title.replace("{done}", &words.copying(done(outcome.change), cx))
    });
    let (title, told) = match finished {
        Some(title) => (title, Some(told)),
        None => (told, None),
    };
    let accent = theme::color(Token::AccentText, cx);
    let icon = Icon::new(IconName::Check).text_color(accent);
    Some(banner("files-done", icon, title, told, Vec::new(), cx))
}

fn status(view: &View, shown: &FilesWindow, words: &Words, cx: &App) -> Div {
    let naming = shown.naming.as_ref().map(|_| {
        let help = on_this_system(Text::RenamingHelp, Text::RenamingHelpOffMac, cx);
        words.get(help).to_owned()
    });
    let is_slow = view.shows_under_way;
    let counting = shown.question.as_ref().and_then(|question| match question {
        FilesQuestion::Delete(deleting) if deleting.is_counting => {
            Some(words.about(Text::CountingFiles, &deleting.name))
        }
        _ => None,
    });
    let busy = under_way(shown, words, cx).filter(|_| is_slow).or(counting);
    let is_busy = naming.is_none() && busy.is_some();
    let told = naming.or(busy);
    let told = told.unwrap_or_else(|| counted(shown, words, cx));
    h_flex()
        .flex_none()
        .w_full()
        .h(layout::FILES_BAR_HEIGHT)
        .px(layout::TERMINAL_INSET)
        .gap(layout::GAP)
        .border_t_1()
        .border_color(cx.theme().border)
        .text_size(layout::SMALL_TEXT)
        .text_color(cx.theme().muted_foreground)
        .when(is_busy, |bar| {
            bar.child(Spinner::new().xsmall().color(cx.theme().muted_foreground))
        })
        .child(
            labelled("files-status", Role::Status, told.clone().into())
                .min_w_0()
                .truncate()
                .child(told),
        )
}

fn banner(
    id: &'static str,
    icon: Icon,
    title: String,
    told: Option<String>,
    buttons: Vec<Button>,
    cx: &App,
) -> Div {
    let label = match &told {
        Some(told) => format!("{title} {told}"),
        None => title.clone(),
    };
    h_flex()
        .flex_none()
        .w_full()
        .gap(layout::GAP)
        .px(layout::TERMINAL_INSET)
        .py(layout::GAP)
        .bg(cx.theme().group_box)
        .border_b_1()
        .border_color(cx.theme().border)
        .child(icon.small().flex_none())
        .child(
            labelled(id, Role::Status, label.into())
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(title)
                .children(
                    told.map(|told| div().text_color(cx.theme().muted_foreground).child(told)),
                ),
        )
        .children(buttons)
}

fn banners(view: &View, shown: &FilesWindow, words: &Words, cx: &Context<View>) -> Vec<Div> {
    let quiet = cx.theme().muted_foreground;
    let caution = theme::color(Token::StatusNeedsYou, cx);
    let host = &shown.host;
    let read_only = shown.is_read_only.then(|| {
        let icon = Icon::new(MoreIcons::Lock).text_color(quiet);
        let (title, told) = match view.refused_drop {
            Some(_) => {
                let (on_mac, off_mac) =
                    (Text::ReadOnlyCannotUpload, Text::ReadOnlyCannotUploadOffMac);
                (on_this_system(on_mac, off_mac, cx), None)
            }
            None => {
                let next = words.about(Text::PairAgainToChange, &shown.host_name);
                (Text::OnlyBrowseAndDownload, Some(next))
            }
        };
        let title = words.get(title).to_owned();
        banner("files-read-only", icon, title, told, Vec::new(), cx)
    });
    let protected = shown.protected.as_ref().map(|name| {
        let host = host.clone();
        let leave = Button::new("dismiss-protected")
            .plain(cx)
            .small()
            .label(words.get(Text::GotIt))
            .on_click(move |_, _, cx| act(&host, FilesAct::DismissProtected, cx));
        banner(
            "files-protected",
            Icon::new(MoreIcons::Lock).text_color(caution),
            words.about(Text::CannotDelete, name),
            Some(words.get(Text::HoldsProtectedTold).to_owned()),
            vec![leave],
            cx,
        )
    });
    let too_old = shown.is_allowed
        && shown.is_reached
        && !shown.is_too_old
        && !shown.is_read_only
        && !shown.takes_uploads;
    let no_uploads = too_old.then(|| {
        let host = host.clone();
        let update = Button::new("update-host-service")
            .plain(cx)
            .small()
            .label(words.asking(Text::UpdateHostServiceEllipsis, cx))
            .on_click(move |_, _, cx| app::show_host_service(host.clone(), cx));
        let told = words.about(Text::UpdateToUploadFiles, &shown.host_name);
        banner(
            "files-no-uploads",
            Icon::new(MoreIcons::Upload).text_color(quiet),
            told,
            None,
            vec![update],
            cx,
        )
    });
    let outside = shown.outside.as_ref().map(|path| {
        let (to_see, to_leave) = (host.clone(), host.clone());
        let see = Button::new("see-how-to-add")
            .plain(cx)
            .small()
            .label(words.asking(Text::AllowedFoldersEllipsis, cx))
            .on_click(move |_, _, cx| see_allowed_folders(&to_see, cx));
        let leave = Button::new("dismiss-outside")
            .plain(cx)
            .small()
            .label(words.get(Text::GotIt))
            .on_click(move |_, _, cx| act(&to_leave, FilesAct::DismissOutside, cx));
        banner(
            "files-outside",
            Icon::new(IconName::Info).text_color(quiet),
            words.get(Text::CannotShowInFiles).to_owned(),
            Some(words.about(Text::OutsideAllowed, path)),
            vec![see, leave],
            cx,
        )
    });
    let gone = shown
        .transfers
        .iter()
        .find(|kept| kept.is_to_open && kept.status == TransferStatus::Failed(FilesTrouble::Gone));
    let gone = gone.map(|kept| {
        let (id, host) = (kept.id, host.clone());
        let leave = Button::new("dismiss-gone")
            .plain(cx)
            .small()
            .label(words.get(Text::GotIt))
            .on_click(move |_, _, cx| act(&host, FilesAct::DismissTransfer(id), cx));
        banner(
            "files-gone",
            Icon::new(IconName::TriangleAlert).text_color(caution),
            words.about(Text::NamedFileIsGone, &kept.name),
            Some(words.get(Text::FileIsGoneTold).to_owned()),
            vec![leave],
            cx,
        )
    });
    let has_old = shown.is_read && !shown.items.is_empty();
    let offline = (has_old && !shown.is_reached).then(|| {
        banner(
            "files-offline",
            Icon::new(MoreIcons::WifiOff).text_color(quiet),
            words.about(Text::NamedHostIsOffline, &shown.host_name),
            Some(words.get(Text::ReloadsWhenBack).to_owned()),
            Vec::new(),
            cx,
        )
    });
    let trouble = shown.trouble.filter(|_| has_old && shown.is_reached);
    let trouble = trouble.map(|trouble| {
        let host = host.clone();
        let again = Button::new("reload-files")
            .plain(cx)
            .small()
            .label(words.get(Text::TryAgain))
            .on_click(move |_, _, cx| act(&host, FilesAct::Reload, cx));
        banner(
            "files-trouble",
            Icon::new(IconName::TriangleAlert).text_color(cx.theme().danger),
            words.get(Text::CannotShowFolder).to_owned(),
            Some(why(trouble, words)),
            vec![again],
            cx,
        )
    });
    let done = what_was_done(shown, words, cx);
    [
        read_only, no_uploads, outside, protected, gone, offline, trouble, done,
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn instead(
    icon: Icon,
    title: String,
    told: Option<String>,
    button: Option<Button>,
    cx: &App,
) -> Div {
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .px(layout::PAGE_INSET)
        .child(
            v_flex()
                .max_w(layout::EMPTY_PAGE_WIDTH)
                .items_center()
                .text_center()
                .gap(layout::GAP)
                .child(
                    div()
                        .text_color(cx.theme().muted_foreground)
                        .child(icon.large()),
                )
                .child(heading(&title, layout::BODY_TEXT))
                .children(told.map(|told| note(&told, cx)))
                .children(button),
        )
}

fn loading(words: &Words, cx: &App) -> Div {
    let color = cx.theme().muted_foreground;
    let told = words.get(Text::LoadingFolder);
    v_flex().size_full().items_center().justify_center().child(
        labelled("loading-files", Role::Status, told.into())
            .flex()
            .items_center()
            .gap(layout::GAP)
            .text_color(color)
            .child(Spinner::new().small().color(color))
            .child(told),
    )
}

fn why_empty(view: &View, shown: &FilesWindow, words: &Words, cx: &Context<View>) -> Option<Div> {
    let host = shown.host.clone();
    let reload = {
        let host = host.clone();
        Button::new("reload-files")
            .plain(cx)
            .label(words.get(Text::TryAgain))
            .on_click(move |_, _, cx| act(&host, FilesAct::Reload, cx))
    };
    if shown.is_too_old {
        let update = Button::new("update-host-service")
            .main(cx)
            .label(words.asking(Text::UpdateHostServiceEllipsis, cx))
            .on_click(move |_, _, cx| app::show_host_service(host.clone(), cx));
        return Some(instead(
            Icon::new(MoreIcons::RotateCw),
            words.get(Text::UpdateToManageFiles).to_owned(),
            Some(words.service_is_old(&shown.host_name, view.version_gap(cx).as_ref())),
            Some(update),
            cx,
        ));
    }
    if shown.is_read && !shown.items.is_empty() {
        return None;
    }
    if !shown.is_reached {
        let to_try = shown.host.clone();
        let again = Button::new("try-host-again")
            .plain(cx)
            .label(words.get(Text::TryAgain))
            .on_click(move |_, _, cx| {
                app::apply_later(Action::TryHostAgain(to_try.clone()), cx);
            });
        return Some(instead(
            Icon::new(MoreIcons::WifiOff),
            words.about(Text::NamedHostIsOffline, &shown.host_name),
            Some(words.get(Text::ReloadsWhenBack).to_owned()),
            Some(again),
            cx,
        ));
    }
    if shown.is_loading_rest {
        return Some(loading(words, cx));
    }
    let trouble = shown.trouble.or(shown.allowed.trouble);
    if let Some(trouble) = trouble {
        if trouble == FilesTrouble::NotAllowed {
            let see = Button::new("see-how-to-add")
                .plain(cx)
                .label(words.get(Text::HowToAddFolder))
                .on_click(move |_, _, cx| see_allowed_folders(&host, cx));
            return Some(instead(
                Icon::new(MoreIcons::Lock),
                words.get(Text::CannotOpenFolder).to_owned(),
                Some(words.get(Text::FolderNotAllowedTold).to_owned()),
                Some(see),
                cx,
            ));
        }
        let told = match trouble {
            FilesTrouble::AccessDenied => words.get(Text::FolderNotPermitted).to_owned(),
            FilesTrouble::Gone => words.get(Text::FolderNotThere).to_owned(),
            trouble => why(trouble, words),
        };
        return Some(instead(
            Icon::new(IconName::TriangleAlert).text_color(cx.theme().danger),
            words.get(Text::CannotShowFolder).to_owned(),
            Some(told),
            Some(reload),
            cx,
        ));
    }
    if shown.allowed.is_known && shown.allowed.folders.is_empty() {
        let see = Button::new("see-how-to-add")
            .plain(cx)
            .label(words.get(Text::HowToAddFolder))
            .on_click(move |_, _, cx| see_allowed_folders(&host, cx));
        return Some(instead(
            Icon::new(IconName::Folder),
            words.get(Text::NoAllowedFolders).to_owned(),
            None,
            Some(see),
            cx,
        ));
    }
    if !shown.is_read {
        return Some(loading(words, cx));
    }
    if !shown.search.is_empty() {
        let folder = shown.trail.last();
        let folder = folder.map(|folder| folder_view::name(&folder.name, words));
        let title = words.about(Text::NoFilesHere, &shown.search);
        let see = Button::new("see-allowed-folders")
            .plain(cx)
            .label(words.asking(Text::AllowedFoldersEllipsis, cx))
            .on_click(move |_, _, cx| see_allowed_folders(&host, cx));
        return Some(instead(
            Icon::new(IconName::Search),
            title.replace("{folder}", folder.unwrap_or(&shown.host_name)),
            Some(words.get(Text::MayNotBeAllowedYet).to_owned()),
            Some(see),
            cx,
        ));
    }
    let can = shown.can_upload();
    let upload = can.then(|| {
        Button::new("upload-first-files")
            .plain(cx)
            .label(words.asking(Text::UploadEllipsis, cx))
            .on_click(cx.listener(|view, _, window, cx| view.upload(window, cx)))
    });
    Some(instead(
        Icon::new(IconName::Folder),
        words.get(Text::FolderIsEmpty).to_owned(),
        can.then(|| words.get(Text::FolderIsEmptyTold).to_owned()),
        upload,
        cx,
    ))
}

fn columns(shown: &FilesWindow, words: &Words, cx: &Context<View>) -> Div {
    let column = |by: FileOrder, name| {
        let is_sorted = shown.sort.by == by;
        let (host, sort) = (shown.host.clone(), shown.sort.chosen_again(by));
        let name = words.get(name);
        let way = directions(by)
            .into_iter()
            .find(|(descending, _)| is_sorted && *descending == shown.sort.descending);
        let label = match way {
            Some((_, way)) => format!("{name}, {}", words.get(way)),
            None => name.to_owned(),
        };
        div()
            .id(name)
            .role(Role::ColumnHeader)
            .aria_label(label)
            .test_support()
            .flex()
            .items_center()
            .gap(layout::TAG_GAP)
            .when(is_sorted, |column| {
                column
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().foreground)
            })
            .child(name)
            .when(is_sorted, |column| {
                let icon = if shown.sort.descending {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronUp
                };
                column.child(Icon::new(icon).xsmall())
            })
            .on_click(move |_, _, cx| act(&host, FilesAct::Sort(sort), cx))
    };
    h_flex()
        .flex_none()
        .w_full()
        .h(layout::FILE_HEADER_HEIGHT)
        .px(layout::PAGE_INSET)
        .gap(layout::WIDE_GAP)
        .border_b_1()
        .border_color(cx.theme().border)
        .text_size(layout::SMALL_TEXT)
        .text_color(cx.theme().muted_foreground)
        .child(column(FileOrder::Name, Text::FileName).flex_1())
        .child(column(FileOrder::Modified, Text::FileDateModified).w(layout::FILE_DATE_WIDTH))
        .child(
            column(FileOrder::Size, Text::FileSize)
                .justify_end()
                .w(layout::FILE_SIZE_WIDTH),
        )
}

fn files(
    view: &View,
    shown: &FilesWindow,
    words: &Words,
    window: &Window,
    cx: &mut Context<View>,
) -> Div {
    let instead = why_empty(view, shown, words, cx);
    let has_rows = instead.is_none();
    let is_naming = view.naming.is_some();
    let name = shown.trail.last();
    let name = name.map(|folder| folder_view::name(&folder.name, words));
    let name = words.about(Text::FileList, name.unwrap_or(&shown.host_name));
    let is_in_front = window.is_window_active() && view.list.contains_focused(window, cx);
    let rows = has_rows.then(|| {
        let look = Look {
            words: *words,
            is_in_front,
        };
        uniform_list(
            "file-rows",
            shown.items.len(),
            cx.processor(
                move |view: &mut View, range: std::ops::Range<usize>, _, cx| {
                    let Some(shown) = view.shown(cx) else {
                        return Vec::new();
                    };
                    let now = ZonedDateTime::now();
                    let items = shown.items.get(range).unwrap_or_default().iter();
                    items
                        .map(|item| row(view, item, &shown, &look, &now, cx))
                        .collect::<Vec<_>>()
                },
            ),
        )
        .track_scroll(&view.scroll)
        .flex_1()
        .min_h_0()
        .w_full()
        .px(layout::GAP)
        .py(layout::TAG_GAP)
    });
    let pressed = view.pressed_row.clone();
    let entity = cx.entity();
    let takes_drops = shown.can_upload();
    let refuses_drops = shown.is_reached && shown.is_read_only;
    let refused = cx.entity();
    let over = cx.entity();
    let list = div()
        .id("files")
        .role(Role::ListBox)
        .aria_label(name)
        .test_support()
        .track_focus(&view.list)
        .key_context(if is_naming { NAMING } else { CONTEXT })
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .w_full()
        .relative()
        .on_action(cx.listener(View::moved))
        .on_action(cx.listener(View::open_with_key))
        .on_action(cx.listener(View::rename_with_key))
        .on_action(cx.listener(View::look_with_key))
        .when(!is_naming, |list| {
            list.on_action(cx.listener(View::select_all))
                .on_key_down(cx.listener(View::typed))
        })
        .capture_any_mouse_down(move |_, _, _| pressed.set(Some(false)))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|view, _, _, cx| {
                if view.pressed_row.get() == Some(false) {
                    let host = view.shown(cx).map(|shown| shown.host);
                    if let Some(host) = host {
                        act(&host, FilesAct::Select(FileSelect::Nothing), cx);
                    }
                }
            }),
        )
        .when(takes_drops, |list| {
            let hovers = over.clone();
            list.on_drag_move(move |event: &DragMoveEvent<ExternalPaths>, _, cx| {
                let is_here = event.bounds.contains(&event.event.position);
                let count = event.drag(cx).paths().len();
                hovers.update(cx, |view, cx| {
                    let folder = view.dropping.take().and_then(|known| known.folder);
                    let dropping = is_here.then_some(Dropping { count, folder });
                    view.dropping.clone_from(&dropping);
                    cx.notify();
                });
            })
            .on_drop(move |paths: &ExternalPaths, _, cx| {
                over.update(cx, |view, cx| {
                    let into = view.dropping.take().and_then(|known| known.folder);
                    view.dropped(paths, into, cx);
                });
            })
        })
        .when(refuses_drops, |list| {
            list.on_drag_move(move |event: &DragMoveEvent<ExternalPaths>, _, cx| {
                if event.bounds.contains(&event.event.position) {
                    refused.update(cx, View::refuses_drop);
                }
            })
        })
        .children(instead)
        .children(rows)
        .children(drop_hint(view, shown, words, cx));
    let words = *words;
    let list = has_context_menu(
        list,
        move |_, cx| {
            let view = entity.read(cx);
            let Some(shown) = view.shown(cx) else {
                return Menu::new();
            };
            let on_row = view.pressed_row.take();
            let on_row = on_row.unwrap_or(!shown.selected.is_empty());
            context_menu(view, &shown, on_row, &words, cx)
        },
        cx,
    );
    let more = shown.has_more.then(|| {
        let host = shown.host.clone();
        let is_loading = shown.is_loading_more || shown.is_loading_rest;
        let load = Button::new("load-more-files")
            .plain(cx)
            .small()
            .label(words.get(Text::LoadMoreItems))
            .loading(is_loading)
            .disabled(is_loading || !shown.is_reached)
            .on_click(move |_, _, cx| act(&host, FilesAct::LoadMore, cx));
        let told = if shown.is_loading_rest {
            Text::LoadingOtherItems
        } else if shown.trouble.is_some() || !shown.is_reached {
            Text::OtherItemsNotLoaded
        } else {
            Text::OnlyFirstItems
        };
        let told = words.counted(told, grouped(shown.total));
        banner(
            "files-more",
            Icon::new(IconName::Info).text_color(cx.theme().muted_foreground),
            told,
            None,
            vec![load],
            cx,
        )
        .border_b_0()
        .border_t_1()
    });
    v_flex()
        .flex_1()
        .min_h_0()
        .w_full()
        .when(has_rows, |files| files.child(columns(shown, &words, cx)))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(list),
        )
        .children(more)
}

fn grouped(count: usize) -> String {
    let digits = count.to_string();
    let first = digits.len() % 3;
    let mut shown = digits[..first].to_owned();
    for (place, digit) in digits[first..].char_indices() {
        if place % 3 == 0 && !shown.is_empty() {
            shown.push(',');
        }
        shown.push(digit);
    }
    shown
}

fn drop_hint(view: &View, shown: &FilesWindow, words: &Words, cx: &App) -> Option<Div> {
    let dropping = view.dropping.as_ref()?;
    let into = dropping.folder.as_ref();
    let row = into.and_then(|path| shown.items.iter().find(|item| item.path == *path));
    let here = shown.trail.last();
    let here = here.map(|folder| folder_view::name(&folder.name, words));
    let folder = row.map_or(here.unwrap_or_default(), |item| item.name.as_str());
    let told = match dropping.count {
        1 => words.about(Text::DropOneToUpload, folder),
        count => words
            .about(Text::DropToUpload, folder)
            .replace("{count}", &count.to_string()),
    };
    let accent = theme::color(Token::SelectedFill, cx);
    Some(
        div()
            .absolute()
            .inset_0()
            .m(layout::TAG_GAP)
            .rounded(layout::ROW_RADIUS)
            .when(row.is_none(), |over| {
                over.border_2()
                    .border_color(accent)
                    .bg(theme::color(Token::AccentWash, cx))
            })
            .flex()
            .flex_col()
            .justify_end()
            .items_center()
            .pb(layout::GUIDE_GAP)
            .child(
                labelled("drop-hint", Role::Status, told.clone().into())
                    .px(layout::GUIDE_GAP)
                    .py(layout::GAP)
                    .rounded_full()
                    .bg(accent)
                    .text_color(theme::color(Token::OnFill, cx))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(told),
            ),
    )
}

#[derive(Clone, Copy)]
struct Look {
    words: Words,
    is_in_front: bool,
}

fn row(
    view: &View,
    item: &FileItem,
    shown: &FilesWindow,
    look: &Look,
    now: &ZonedDateTime,
    cx: &Context<View>,
) -> AnyElement {
    let words = &look.words;
    let is_selected = shown.selected.contains(&item.path);
    let is_target = view.dropping.as_ref().and_then(|it| it.folder.as_ref()) == Some(&item.path);
    let is_naming = shown
        .naming
        .as_ref()
        .is_some_and(|naming| naming.path == item.path);
    let is_selected = is_selected && !is_naming;
    let is_filled = is_selected && look.is_in_front || is_target;
    let on_fill = theme::color(Token::OnFill, cx);
    let quiet = if is_filled {
        on_fill
    } else {
        cx.theme().muted_foreground
    };
    let icon_color = match (is_filled, item.is_folder) {
        (true, _) => on_fill,
        (false, true) => theme::color(Token::AccentText, cx),
        (false, false) => cx.theme().muted_foreground,
    };
    let date = item.modified_at.map(|at| told_file_time(at, now, words.0));
    let date = date.unwrap_or_else(|| "—".to_owned());
    let held = item.size.filter(|_| !item.is_folder);
    let held = held.map_or_else(|| "—".to_owned(), told_file_size);
    let label = [item.name.as_str(), &date, &held]
        .into_iter()
        .filter(|part| *part != "—")
        .collect::<Vec<_>>()
        .join(", ");
    let naming = view.naming.as_ref();
    let naming = naming.filter(|_| {
        let naming = shown.naming.as_ref();
        naming.is_some_and(|naming| naming.path == item.path)
    });
    let trouble = shown.naming.as_ref().filter(|_| naming.is_some());
    let trouble = trouble.and_then(|naming| naming.trouble);
    let name = match naming {
        Some(naming) => div()
            .w(layout::FILE_NAME_WIDTH)
            .max_w_full()
            .capture_key_down(cx.listener(View::stop_naming))
            .child(
                Input::new(&naming.input)
                    .id("file-name")
                    .small()
                    .aria_label(words.about(Text::NewNameFor, &item.name))
                    .disabled(shown.naming.as_ref().is_some_and(|it| it.is_under_way)),
            ),
        None => div().flex_1().min_w_0().truncate().child(item.name.clone()),
    };
    let (host, path) = (shown.host.clone(), item.path.clone());
    let pressed: Rc<Cell<Option<bool>>> = view.pressed_row.clone();
    let (right_host, right_path) = (host.clone(), path.clone());
    let row = h_flex()
        .id(gpui_kit::ElementId::Name(item.path.clone().into()))
        .role(Role::ListBoxOption)
        .aria_label(label)
        .aria_selected(is_selected || is_naming)
        .test_support()
        .relative()
        .w_full()
        .h(layout::FILE_ROW_HEIGHT)
        .px(layout::WIDE_GAP)
        .gap(layout::WIDE_GAP)
        .rounded(layout::CONTROL_RADIUS)
        .when(is_filled, |row| {
            row.bg(theme::color(Token::SelectedFill, cx))
                .text_color(on_fill)
        })
        .when(is_selected && !is_filled, |row| {
            row.bg(theme::color(Token::SurfaceSelected, cx))
        })
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .gap(layout::GAP)
                .child(icon_of(item).flex_none().text_color(icon_color))
                .child(name),
        )
        .child(
            div()
                .flex_none()
                .w(layout::FILE_DATE_WIDTH)
                .truncate()
                .text_size(layout::LAST_MESSAGE_TEXT)
                .text_color(quiet)
                .child(date),
        )
        .child(
            div()
                .flex_none()
                .w(layout::FILE_SIZE_WIDTH)
                .text_right()
                .text_size(layout::LAST_MESSAGE_TEXT)
                .text_color(quiet)
                .child(held),
        )
        .capture_any_mouse_down(move |event, _, cx| {
            pressed.set(Some(true));
            if event.button == MouseButton::Right && !is_selected {
                let select = FileSelect::Only(right_path.clone());
                app::apply(
                    Action::OnFiles(right_host.clone(), FilesAct::Select(select)),
                    cx,
                );
            }
        });
    if naming.is_some() {
        let trouble = trouble.map(|trouble| name_trouble(trouble, words, cx));
        return row.children(trouble).into_any_element();
    }
    let list = view.list.clone();
    let row = row.on_click(move |event: &ClickEvent, window, cx| {
        list.focus(window, cx);
        if event.click_count() > 1 {
            return act(&host, FilesAct::Open(path.clone()), cx);
        }
        let held = event.modifiers();
        let select = if held.shift {
            FileSelect::Extend(path.clone())
        } else if held.secondary(cx) {
            FileSelect::Toggle(path.clone())
        } else {
            FileSelect::Only(path.clone())
        };
        act(&host, FilesAct::Select(select), cx);
    });
    let row = if item.is_folder && shown.can_upload() {
        let (entity, path): (Entity<View>, _) = (cx.entity(), item.path.clone());
        row.on_drag_move(move |event: &DragMoveEvent<ExternalPaths>, _, cx| {
            let is_here = event.bounds.contains(&event.event.position);
            let count = event.drag(cx).paths().len();
            entity.update(cx, |view, cx| {
                let known = view.dropping.as_ref().and_then(|it| it.folder.as_ref());
                let folder = if is_here {
                    Some(path.clone())
                } else if known == Some(&path) {
                    None
                } else {
                    return;
                };
                view.dragged_over(Some(Dropping { count, folder }), cx);
            });
        })
    } else {
        row
    };
    drag_out::from_row(row, item, shown, cx).into_any_element()
}

fn name_trouble(trouble: FilesTrouble, words: &Words, cx: &App) -> Div {
    let next = match trouble {
        FilesTrouble::InvalidName => Some(Text::BadFileNameTold),
        FilesTrouble::Exists => Some(Text::NothingElseChanged),
        _ => None,
    };
    let (title, next) = (why(trouble, words), next.map(|next| words.get(next)));
    let label = [Some(title.as_str()), next].into_iter().flatten();
    let label = label.collect::<Vec<_>>().join(" ");
    let told = labelled("file-name-trouble", Role::Alert, label.into())
        .flex()
        .items_start()
        .gap(layout::GAP)
        .p(layout::GAP)
        .rounded(layout::CONTROL_RADIUS)
        .bg(cx.theme().popover)
        .border_1()
        .border_color(cx.theme().border)
        .text_size(layout::SMALL_TEXT)
        .child(trouble_mark(cx))
        .child(
            v_flex()
                .child(div().text_color(cx.theme().danger).child(title))
                .children(
                    next.map(|next| div().text_color(cx.theme().muted_foreground).child(next)),
                ),
        );
    div()
        .absolute()
        .top_full()
        .left(layout::WIDE_GAP)
        .child(deferred(
            anchored()
                .snap_to_window_with_margin(layout::GAP)
                .child(told),
        ))
}

fn context_menu(view: &View, shown: &FilesWindow, on_row: bool, words: &Words, cx: &App) -> Menu {
    let keeps_unusable = running(cx) != System::Mac;
    let menu = Menu::new().acts_on(view.list.clone());
    let selected = shown.selected_items();
    let can_change = shown.can_change();
    let add = |menu: Menu, choice: Choice, can: bool| {
        if can || keeps_unusable {
            menu.choice(choice.disabled(!can))
        } else {
            menu
        }
    };
    let written = |text| words.asking(text, cx);
    let read_only = |menu: Menu| {
        if shown.is_read_only {
            let told = words.get(Text::ReadOnlyInFilesMenu);
            menu.separator().choice(Choice::new(told).disabled(true))
        } else {
            menu
        }
    };
    if !on_row || selected.is_empty() {
        let menu = add(
            menu,
            Choice::new(written(Text::NewFolder)).action(NewFolder),
            can_change,
        );
        let menu = add(
            menu,
            Choice::new(written(Text::UploadEllipsis)).action(UploadFiles),
            shown.can_upload(),
        );
        let host = shown.host.clone();
        let reload = Choice::new(written(Text::Reload)).on_choose(move |_, cx| {
            act(&host, FilesAct::Reload, cx);
        });
        return read_only(menu.separator().choice(reload));
    }
    let has_one = selected.len() == 1;
    let has_file = selected.iter().any(|item| !item.is_folder);
    let is_reached = shown.is_reached;
    let open = on_this_system(Text::OpenFile, Text::OpenFileOffMac, cx);
    let menu = add(
        menu,
        Choice::new(written(open)).action(OpenFile),
        is_reached && (has_one || has_file),
    );
    let menu = add(
        menu,
        Choice::new(written(Text::QuickLook)).action(QuickLookSelected),
        is_reached && shown.can_quick_look(),
    );
    let menu = add(
        menu.separator(),
        Choice::new(written(Text::DownloadEllipsis)).action(DownloadFiles),
        shown.can_download(),
    );
    let menu = add(
        menu,
        Choice::new(written(Text::MoveToEllipsis)).action(MoveFiles),
        can_change,
    );
    let menu = add(
        menu,
        Choice::new(written(Text::CopyToEllipsis)).action(CopyFiles),
        can_change,
    );
    let menu = add(
        menu,
        Choice::new(written(Text::Rename)).action(RenameFile),
        can_change && has_one,
    );
    let menu = add(
        menu,
        Choice::new(written(Text::CopyPath)).action(CopyFilePath),
        true,
    );
    if !can_change && !keeps_unusable {
        return read_only(menu);
    }
    read_only(add(
        menu.separator(),
        Choice::new(written(Text::DeleteEllipsis))
            .action(DeleteFiles)
            .destructive(),
        can_change,
    ))
}
